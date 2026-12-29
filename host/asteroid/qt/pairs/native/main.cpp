#include <QAbstractListModel>
#include <QElapsedTimer>
#include <QGuiApplication>
#include <QQuickView>
#include <QQuickItem>
#include <QScreen>
#include <QTest>
#include <QQmlContext>
#include <QQmlComponent>
#include <QAccessible>
#include <QPointingDevice>
#include <QtMath>
#include <memory>
#include <functional>
#include <QProcess>
#include <QImage>
#include <QColor>
#include <QFont>
#include <QFontInfo>
#include <QFontMetricsF>
#include <QTextLayout>
#include <QTextOption>
#include <QTextCharFormat>
#include <QHash>
#include <QTimer>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonArray>
#include <QVariantList>
#include <QDebug>

// Internal reference transport, not the production Exact ABI. QML controls
// are real; application state and action validation live in the Rust driver.
// Keep mounted native controls alive across timer/readout refreshes when
// shared node identities and kinds are unchanged. A real structural change
// resets the model; value changes do not destroy an in-progress contact.
class NativeRowModel final : public QAbstractListModel {
public:
    enum { RowData = Qt::UserRole+1 };
    int rowCount(const QModelIndex &parent={}) const override { return parent.isValid()?0:entries.size(); }
    QVariant data(const QModelIndex &index,int role) const override {
        if(!index.isValid()||index.row()<0||index.row()>=entries.size()||role!=RowData)return {};
        return entries.at(index.row());
    }
    QHash<int,QByteArray> roleNames() const override { return {{RowData,"rowData"}}; }
    void replace(const QVariantList &next) {
        bool same=entries.size()==next.size();
        for(int i=0;same && i<entries.size();++i){
            const auto a=entries.at(i).toMap(), b=next.at(i).toMap();
            same=a.value("node")==b.value("node") && a.value("generation")==b.value("generation") && a.value("kind")==b.value("kind") && a.value("package")==b.value("package") && a.value("tag")==b.value("tag");
        }
        if(!same){beginResetModel();entries=next;endResetModel();return;}
        for(int i=0;i<entries.size();++i)if(entries.at(i)!=next.at(i)){
            entries[i]=next.at(i);
            emit dataChanged(index(i),index(i),{RowData});
        }
    }
private:
    QVariantList entries;
};

class PairBridge : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString token READ token NOTIFY changed)
    Q_PROPERTY(QVariantList rows READ rows NOTIFY changed)
    Q_PROPERTY(QVariantList backgrounds READ backgrounds NOTIFY changed)
    Q_PROPERTY(QAbstractItemModel* rowModel READ rowModel CONSTANT)
    Q_PROPERTY(QAbstractItemModel* scrollModel READ scrollModel CONSTANT)
    Q_PROPERTY(QVariantMap scrollPort READ scrollPort NOTIFY changed)
    Q_PROPERTY(bool scrollSettling READ scrollSettling NOTIFY changed)
    Q_PROPERTY(QVariantList pageIndicators READ pageIndicators NOTIFY changed)
    Q_PROPERTY(QVariantMap gesture READ gesture NOTIFY changed)
    Q_PROPERTY(bool grid READ grid NOTIFY changed)
public:
    QProcess process;
    QTimer wakeTimer;
    PairBridge() {
        profileClock.start();
        wakeTimer.setSingleShot(true);
        QObject::connect(&wakeTimer,&QTimer::timeout,this,[this]{
            if(presentationAcknowledged() && !contactHeld && !scrollHeld && queuedAction.isEmpty()) {
                wakeInFlight=true;
                send({{"type","wake"},{"token",currentToken}});
            }
        });
    }
    bool presentationAcknowledged() const { return ready() && !wakeInFlight && !actionInFlight && acknowledgedSerial==sceneSerial; }
    bool nativeMotionActive() const { return scrollHeld || scrollSettlementPending; }
    bool scrollSettling() const { return nativeMotionActive(); }
    QString token() const { return currentToken; }
    QString documentTitle() const { return currentTitle; }
    QVariantList rows() const { return currentRows; }
    QVariantList backgrounds() const { return currentBackgrounds; }
    QAbstractItemModel* rowModel() { return &rowsStable; }
    QAbstractItemModel* scrollModel() { return &scrollRowsStable; }
    QVariantMap scrollPort() const { return currentScroll; }
    QVariantList pageIndicators() const {return currentPageIndicators;}
    QVariantMap gesture() const { return currentGesture; }
    Q_INVOKABLE void contactBegin() { contactHeld=true; wakeTimer.stop(); }
    Q_INVOKABLE void contactEnd() {
        contactHeld=false;
        if(wakeAfter>=0 && presentationAcknowledged() && queuedAction.isEmpty() && swipeToken.isEmpty() && !scrollHeld)
            wakeTimer.start(qMax(1,wakeAfter));
    }
    Q_INVOKABLE void scrollMotionBegin(){scrollHeld=true;wakeTimer.stop();}
    Q_INVOKABLE void scrollMotionEnd(){
        scrollHeld=false;
        if(!contactHeld && wakeAfter>=0 && presentationAcknowledged() && queuedAction.isEmpty() && swipeToken.isEmpty())
            wakeTimer.start(qMax(1,wakeAfter));
    }
    Q_INVOKABLE void beginSwipe(const QString &token,double node,double generation,double x,double y){
        if(!presentationAcknowledged()||token!=currentToken)return;
        contactHeld=true;
        wakeTimer.stop();
        swipeToken=token;swipeNode=node;swipeGeneration=generation;swipeSamples={};
        swipeClock.start(); sampleSwipe(x,y);
    }
    Q_INVOKABLE void sampleSwipe(double x,double y){
        if(swipeToken.isEmpty()||swipeSamples.size()>=127)return;
        swipeSamples.append(QJsonObject{{"x",x},{"y",y},{"ms",double(swipeClock.nsecsElapsed())/1000000.}});
    }
    Q_INVOKABLE void endSwipe(double x,double y){
        if(swipeToken.isEmpty())return;
        swipeSamples.append(QJsonObject{{"x",x},{"y",y},{"ms",double(swipeClock.nsecsElapsed())/1000000.}});
        if(swipeSamples.size()<3){cancelSwipe();return;}
        const auto token=swipeToken; swipeToken.clear();contactHeld=false;
        actionInFlight=true;
        send({{"type","swipe"},{"token",token},{"node",swipeNode},{"generation",swipeGeneration},{"points",swipeSamples}});
    }
    Q_INVOKABLE void cancelSwipe(){
        swipeToken.clear();swipeSamples={};contactEnd();
    }
    bool grid() const { return currentGrid; }
    bool ready() const { return !currentToken.isEmpty(); }
    void send(const QJsonObject &v) {
        process.write(QJsonDocument(v).toJson(QJsonDocument::Compact) + "\n");
    }
    QVariantMap actionIdentity(double node,double generation) const {
        for(const auto &entry:currentRows){
            const auto row=entry.toMap();
            if(row.value("node").toDouble()==node && row.value("generation").toDouble()==generation
                && row.value("enabled").toBool() && row.value("kind").toString()!="text")
                return {{"node",row.value("node")},{"generation",row.value("generation")},
                    {"kind",row.value("kind")},{"label",row.value("label")},{"rect",row.value("rect")}};
        }
        return {};
    }
    QVariantMap scrollIdentity(double node,double generation) const {
        if(currentScroll.value("node").toDouble()!=node || currentScroll.value("generation").toDouble()!=generation)return {};
        return {{"node",currentScroll.value("node")},{"generation",currentScroll.value("generation")},
            {"rect",currentScroll.value("rect")},{"content_height",currentScroll.value("content_height")}};
    }
    // An admitted motion lends at most one in-flight offset plus the newest
    // sample. Motion never resets native delegates or queues unbounded work.
    // Route/port reincarnation is not a valid sample target.
    void queueScroll(const QString &token,double node,double generation,double offset,bool final){
        wakeTimer.stop();
        if(token!=currentToken || !qIsFinite(offset)||offset<0){if(final){qCritical()<<"native final scroll admission refused";QCoreApplication::exit(27);}return;}
        const auto identity=scrollIdentity(node,generation);
        if(identity.isEmpty()){if(final){qCritical()<<"native final scroll port vanished";QCoreApplication::exit(27);}return;}
        if(!final && (!scrollHeld || !currentScroll.value("contour_motion").toBool())) return;
        if(!queuedAction.isEmpty() && queuedAction.value("type")!="scroll"){
            if(final){qCritical()<<"native scroll settlement conflicts with action";QCoreApplication::exit(27);}
            return;
        }
        if(!final && !queuedAction.isEmpty())++contourCoalesced;
        if(final && currentScroll.value("contour").toBool()) { scrollSettlementPending=true; emit changed(); }
        queuedIdentity=identity;
        queuedAction={{"type","scroll"},{"node",node},{"generation",generation},{"offset",offset},{"motion_sample",!final},{"contour",currentScroll.value("contour").toBool()}};
        flushAction();
    }
    Q_INVOKABLE void sampleScroll(const QString &token,double node,double generation,double offset){
        queueScroll(token,node,generation,offset,false);
    }
    Q_INVOKABLE void settleScroll(const QString &token,double node,double generation,double offset){
        queueScroll(token,node,generation,offset,true);
    }
    void submitAction(const QString &token,double node,double generation,QJsonObject request){
        wakeTimer.stop();
        if(token!=currentToken || !queuedAction.isEmpty()){
            qCritical()<<"native action admission refused before transfer";QCoreApplication::exit(25);return;
        }
        queuedIdentity=actionIdentity(node,generation);
        if(queuedIdentity.isEmpty()){qCritical()<<"native semantic action vanished";QCoreApplication::exit(25);return;}
        queuedAction=request;
        flushAction();
    }
    void flushAction(){
        if(queuedAction.isEmpty()||!presentationAcknowledged())return;
        auto request=queuedAction;
        queuedAction={};
        // A timer may have revised the caption since a physical contact began.
        // Never retarget: require the exact same enabled native action identity,
        // generation, role, accessible name and measured geometry.
        const auto actual=request.value("type")=="scroll"
            ? scrollIdentity(request.value("node").toDouble(),request.value("generation").toDouble())
            : actionIdentity(request.value("node").toDouble(),request.value("generation").toDouble());
        if(request.value("type")=="scroll" && request.value("contour").toBool()){
            // Only same live port can accept a coalesced sample after an
            // intervening contour revision remeasured its content extent.
            if(actual.isEmpty()||queuedIdentity.value("node")!=actual.value("node")||
                queuedIdentity.value("generation")!=actual.value("generation")){
                if(!request.value("motion_sample").toBool()){qCritical()<<"native final scroll generation retired";QCoreApplication::exit(27);}
                return;
            }
            // Native Flickable may have moved against the previously
            // acknowledged range while Exact reflowed text in the new one.
            const double h=actual.value("rect").toList().value(3).toDouble();
            const double limit=qMax(0.,actual.value("content_height").toDouble()-h);
            request["offset"]=qBound(0.,request.value("offset").toDouble(),limit);
            queuedIdentity=actual;
        }
        if(queuedIdentity!=actual){
            qCritical()<<"native semantic action changed before acknowledgment";QCoreApplication::exit(25);return;
        }
        request["token"]=currentToken;
        actionInFlight=true;
        if(request.value("motion_sample").toBool())++contourSamplesSent;
        else if(request.value("type")=="scroll" && request.value("contour").toBool())finalScrollInFlight=true;
        if(request.value("type")=="scroll" && request.value("contour").toBool() &&
            qgetenv("EXACT_WATCH_CONTOUR_PROFILE")=="1" && profileSequence<256){
            if(!profilePending.isEmpty()){qCritical()<<"native contour profile overlap";QCoreApplication::exit(30);return;}
            request["profile_id"]=++profileSequence;
            profilePending={{"profile_id",profileSequence},{"offset",request.value("offset")},
                {"motion",request.value("motion_sample")},{"requested_token",currentToken},{"qt_metric_count",0},{"qt_metric_us",0}};
            profileStartedNs=profileClock.nsecsElapsed();
        }
        send(request);
    }
    Q_INVOKABLE void press(const QString &token, double node, double generation) {
        submitAction(token,node,generation,{{"type","press"},{"node",node},{"generation",generation}});
    }
    Q_INVOKABLE void toggle(const QString &token, double node, double generation, bool checked) {
        submitAction(token,node,generation,{{"type","toggle"},{"node",node},{"generation",generation},{"checked",checked}});
    }
    Q_INVOKABLE void nativeViewEvent(const QString &token,double node,double generation,const QString &event,const QVariantList &args) {
        if(!presentationAcknowledged() || token!=currentToken) return;
        const auto identity=actionIdentity(node,generation);
        if(identity.value("kind")!="native-view") return;
        actionInFlight=true;
        send({{"type","view"},{"token",token},{"node",node},{"generation",generation},
              {"event",event},{"args",QJsonArray::fromVariantList(args)}});
    }
    void acknowledge(const QJsonArray &mounts={}) {
        if (!ready() || sceneSerial == sentSerial) return;
        sentSerial = sceneSerial;
        send({{"type","ack"},{"token",currentToken},{"mounts",mounts}});
    }
    QString configureMetrics(const QFont &nativeFont,double dpr,const QColor &foreground){
        stockLabelFont=nativeFont;
        // Use the actual resolved family of the same stock QML Label, not a
        // guessed bitmap font or app-specific typeface.
        stockLabelFont.setFamily(QFontInfo(nativeFont).family());
        metricEpoch=stockLabelFont.toString()+QStringLiteral("|")+QString::number(dpr,'g',8)+QStringLiteral("|")+foreground.name();
        qInfo()<<"native Qt typography source"<<stockLabelFont.family()<<stockLabelFont.pixelSize()<<"DPR"<<dpr;
        return metricEpoch;
    }
    void measureText(const QJsonObject &message){
        QElapsedTimer metricClock;if(!profilePending.isEmpty())metricClock.start();
        const auto req=message.value("request").toObject();
        QJsonObject reply{{"type","measure_text_result"},{"id",message.value("id")},{"epoch",metricEpoch}};
        auto refuse=[&](const QString &why){reply.insert("error",why);send(reply);};
        if(metricEpoch.isEmpty()||req.value("epoch").toString()!=metricEpoch){
            refuse("stale metric epoch");return;
        }
        auto fontFor=[&](const QJsonObject &style,QFont &f)->bool{
            const auto size=style.value("size").toDouble(-1);
            const auto weight=style.value("weight").toInt(400);
            const auto stretch=style.value("stretch").toDouble(100);
            const auto spacing=style.value("spacing").toDouble();
            // An unknown registered family cannot truthfully be measured as
            // the default native Label. The stock font registry is explicit.
            if(!qIsFinite(size)||size<=0||size>256||style.value("family_id").toInt()!=0||
                !qIsFinite(stretch)||stretch<1||stretch>400||!qIsFinite(spacing))return false;
            f=stockLabelFont;
            f.setPixelSize(qMax(1,qRound(size)));
            f.setWeight(static_cast<QFont::Weight>(qBound(100,weight<=0?400:weight,900)));
            f.setItalic(style.value("italic").toString()!="Normal");
            f.setStretch(qRound(stretch));
            f.setLetterSpacing(QFont::AbsoluteSpacing,spacing);
            return true;
        };
        const auto runs=req.value("runs").toArray();
        if(runs.isEmpty()||runs.size()>128){refuse("unsupported native text runs");return;}
        QFont strut;
        const auto strutStyle=req.value("strut").toObject();
        if(!fontFor(strutStyle,strut)){refuse("unsupported stock strut font");return;}
        QString text;QList<QTextLayout::FormatRange> formats;
        for(const auto &entry:runs){
            const auto run=entry.toObject();QFont font;
            if(!fontFor(run.value("style").toObject(),font)){refuse("unsupported stock text font");return;}
            const auto part=run.value("text").toString();
            QTextLayout::FormatRange range;
            range.start=text.size();range.length=part.size();range.format.setFont(font);
            formats.append(range);text+=part;
        }
        if(text.size()>8192){refuse("native text request too large");return;}
        const auto offer=req.value("width").toObject();
        const auto kind=offer.value("kind").toString();
        const auto ws=req.value("white_space").toString();
        QTextOption option;
        option.setTextDirection(req.value("direction").toString()=="Rtl"?Qt::RightToLeft:Qt::LeftToRight);
        const auto wrap=req.value("overflow_wrap").toString();
        const bool nowrap=ws=="Nowrap"||ws=="Pre"||kind=="max";
        option.setWrapMode(nowrap?QTextOption::NoWrap:
            (wrap=="Anywhere"||wrap=="BreakWord"?QTextOption::WrapAtWordBoundaryOrAnywhere:QTextOption::WordWrap));
        if(ws=="Pre"||ws=="PreWrap")option.setFlags(QTextOption::IncludeTrailingSpaces);
        const auto offered=offer.value("value").toDouble();
        if(kind=="definite"&&(!qIsFinite(offered)||offered<0)){refuse("invalid native text width");return;}
        if(kind!="definite"&&kind!="min"&&kind!="max"){refuse("unknown native text offer");return;}
        const double lineWidth=nowrap?1000000.:(kind=="min"?1.:qMax(0.1,offered));
        const auto indent=req.value("indent").toDouble();
        if(!qIsFinite(indent)){refuse("invalid text indent");return;}
        QTextLayout layout(text,strut);
        layout.setTextOption(option);
        layout.setFormats(formats);
        double width=0,height=0,baseline=0;
        const auto nativeStrut=QFontMetricsF(strut);
        const double explicitLine=strutStyle.value("line_height").isDouble()?strutStyle.value("line_height").toDouble():-1.;
        const int clamp=req.value("clamp").toInt();
        layout.beginLayout();
        int count=0;
        while(true){
            QTextLine line=layout.createLine();
            if(!line.isValid())break;
            line.setLineWidth(qMax(0.1,lineWidth-(count==0?indent:0.)));
            const auto lineHeight=explicitLine>=0?explicitLine:qMax(line.height(),nativeStrut.height());
            if(count==0)baseline=qMax(0.,line.ascent()+(lineHeight-line.height())/2.);
            width=qMax(width,line.naturalTextWidth()+(count==0?indent:0.));
            height+=lineHeight;++count;
            if(clamp>0&&count>=clamp)break;
            if(count>8192){layout.endLayout();refuse("native text line bound exceeded");return;}
        }
        layout.endLayout();
        if(count==0){height=explicitLine>=0?explicitLine:nativeStrut.height();baseline=qMin(height,nativeStrut.ascent());}
        if(!qIsFinite(width)||!qIsFinite(height)||!qIsFinite(baseline)||width<0||height<0||baseline<0||baseline>height+1e-6){
            refuse("invalid actual stock text metrics");return;
        }
        reply.insert("metrics",QJsonArray{qCeil(width),qCeil(height),baseline});
        send(reply);
        // Never put user text in the measurement receipt log.
        if(!profilePending.isEmpty()){
            profilePending["qt_metric_count"]=profilePending.value("qt_metric_count").toInt()+1;
            profilePending["qt_metric_us"]=profilePending.value("qt_metric_us").toDouble()+metricClock.nsecsElapsed()/1000.;
        }
        ++metricReceipts;
        if(metricReceipts==1)qInfo()<<"actual native Qt text measurement receipt"<<qCeil(width)<<qCeil(height)<<baseline;
    }
public slots:
    void invalidateMetrics(){
        if(metricEpoch.isEmpty())return;
        // The desktop proof process is fixed to one measured native font and
        // display. Never reuse cached glyph receipts after an actual change.
        qCritical()<<"native Qt typography changed; restart native layout session";
        metricEpoch.clear();process.kill();QCoreApplication::exit(28);
    }
public:
    void receive() {
        while (process.canReadLine()) {
            const auto line=process.readLine();
            const auto doc=QJsonDocument::fromJson(line);
            const auto v=doc.object();
            if(v.value("type")=="measure_text") {
                measureText(v);
            } else if(v.value("type")=="scene") {
                wakeTimer.stop();
                wakeInFlight=false;
                actionInFlight=false;
                if(finalScrollInFlight){finalScrollInFlight=false;scrollSettlementPending=false;}
                currentToken=v.value("token").toString();
                currentTitle=v.value("title").toString();
                wakeAfter=v.value("wake_after_ms").isDouble()?v.value("wake_after_ms").toInt():-1;
                currentRows=v.value("rows").toArray().toVariantList();
                QVariantList fixed, scrolling;
                for(const auto &item:currentRows){
                    if(item.toMap().value("scrolling").toBool()) scrolling.append(item);
                    else fixed.append(item);
                }
                rowsStable.replace(fixed);
                scrollRowsStable.replace(scrolling);
                const bool oldContour=currentScroll.value("contour").toBool();const auto oldPort=currentScroll.value("node");const auto oldGeneration=currentScroll.value("generation");
                currentScroll=v.value("scroll").toObject().toVariantMap();
                if(oldContour&&(!currentScroll.value("contour").toBool()||oldPort!=currentScroll.value("node")||oldGeneration!=currentScroll.value("generation")))qInfo()<<"native contour owner retired"<<oldPort.toInt()<<oldGeneration.toInt();
                if(currentScroll.value("contour").toBool() && contourReceipts<64){
                    QJsonArray widths;
                    for(auto entry:scrolling){
                        const auto row=entry.toMap();const auto rect=row.value("rect").toList();
                        if(row.value("control_kind").toString()=="list-row"&&rect.size()==4)
                            widths.append(QJsonObject{{"node",row.value("node").toInt()},{"generation",row.value("generation").toInt()},
                                {"x",rect[0].toDouble()},{"y",rect[1].toDouble()},{"width",rect[2].toDouble()},{"height",rect[3].toDouble()}});
                    }
                    const auto receipt=QJsonObject{{"token",currentToken},{"offset",currentScroll.value("offset").toDouble()},
                        {"native_motion",scrollHeld},{"sent",contourSamplesSent},{"coalesced",contourCoalesced},{"port_node",currentScroll.value("node").toInt()},{"port_generation",currentScroll.value("generation").toInt()},{"port",QJsonArray::fromVariantList(currentScroll.value("rect").toList())},{"content_height",currentScroll.value("content_height").toDouble()},{"rows",widths}};
                    qInfo().noquote()<<"actual shared contour motion receipt"<<QJsonDocument(receipt).toJson(QJsonDocument::Compact);
                    ++contourReceipts;
                }
                currentPageIndicators=v.value("page_indicators").toArray().toVariantList();
                const auto gestures=v.value("gestures").toArray();
                currentGesture=gestures.size()==1?gestures.at(0).toObject().toVariantMap():QVariantMap{};
                currentBackgrounds=v.value("backgrounds").toArray().toVariantList();
                currentGrid=v.value("grid").toBool();
                ++sceneSerial;
                if(!profilePending.isEmpty()){
                    profilePending["scene_serial"]=double(sceneSerial);
                    profilePending["scene_token"]=currentToken;
                    profilePending["scene_receive_us"]=(profileClock.nsecsElapsed()-profileStartedNs)/1000.;
                }
                emit changed();
            } else if(v.value("type")=="error") {
                qCritical() << v.value("message").toString(); QCoreApplication::exit(5);
            } else if(v.value("type")=="acked") {
                acknowledgedSerial=sceneSerial;
                if(!profilePending.isEmpty()){
                    const double total=(profileClock.nsecsElapsed()-profileStartedNs)/1000.;
                    const double sceneReceived=profilePending.value("scene_receive_us").toDouble(-1.);
                    if(profilePending.value("scene_serial").toDouble()!=double(sceneSerial)||
                        profilePending.value("scene_token").toString()!=v.value("token").toString()||
                        !profilePending.value("turn_us").isDouble()||!profilePending.value("stage_us").isDouble()||sceneReceived<0||total<sceneReceived){
                        qCritical()<<"native contour profile missing correlated actual frame acknowledgement";QCoreApplication::exit(30);return;
                    }
                    profilePending["roundtrip_us"]=total;
                    profilePending["presentation_after_scene_us"]=total-sceneReceived;
                    profilePending["acknowledged_token"]=v.value("token");
                    qInfo().noquote()<<"actual native contour profile"<<QJsonDocument(profilePending).toJson(QJsonDocument::Compact);
                    profilePending={};
                }
                const bool actionQueued=!queuedAction.isEmpty();
                flushAction();
                if(!actionQueued && wakeAfter>=0 && swipeToken.isEmpty() && !contactHeld && !scrollHeld) wakeTimer.start(qMax(1,wakeAfter));
                emit acknowledged(v.value("token").toString());
            } else if(v.value("type")=="scroll_result") {
                const auto status=v.value("status").toString();
                qInfo()<<"native shared scroll result"<<status<<"offset"<<v.value("offset").toDouble();
                if(!profilePending.isEmpty()){
                    if(v.value("profile_id")!=profilePending.value("profile_id")){qCritical()<<"native contour profile turn identity mismatch";QCoreApplication::exit(30);return;}
                    profilePending["turn_us"]=v.value("turn_us");
                    profilePending["status"]=status;
                }
                if(status!="Applied" && status!="NoChange")QCoreApplication::exit(27);
            } else if(v.value("type")=="contour_profile") {
                if(profilePending.isEmpty()||v.value("profile_id")!=profilePending.value("profile_id")){
                    qCritical()<<"native contour profile stage identity mismatch";QCoreApplication::exit(30);return;
                }
                profilePending["stage_us"]=v.value("stage_us");
            } else if(v.value("type")=="gesture_result") {
                const auto status=v.value("status").toString();
                qInfo()<<"native shared swipe result"<<status;
                if(status!="Applied" && status!="NoChange")QCoreApplication::exit(24);
            } else if(v.value("type")=="clock") {
                qInfo()<<"native shared clock wake"<<v.value("monotonic_ms").toDouble();
            } else if(v.value("type")=="result") {
                const auto status=v.value("status").toString();
                qInfo() << "native pair result" << status;
                if (status!="Applied") QCoreApplication::exit(13);
            }
        }
    }
signals:
    void changed();
    void acknowledged(const QString &token);
private:
    QString currentToken, currentTitle, metricEpoch;
    QFont stockLabelFont;
    int metricReceipts=0;
    int contourReceipts=0,contourSamplesSent=0,contourCoalesced=0;
    QElapsedTimer profileClock;
    qint64 profileStartedNs=0;
    int profileSequence=0;
    QJsonObject profilePending;
    quint64 sceneSerial=0, sentSerial=0, acknowledgedSerial=0;
    int wakeAfter=-1;
    bool wakeInFlight=false, actionInFlight=false, contactHeld=false, scrollHeld=false;
    bool scrollSettlementPending=false,finalScrollInFlight=false;
    QJsonObject queuedAction;
    QVariantMap queuedIdentity;
    NativeRowModel rowsStable,scrollRowsStable;
    QVariantMap currentGesture,currentScroll;
    QVariantList currentPageIndicators;
    QElapsedTimer swipeClock;
    QString swipeToken;
    double swipeNode=0,swipeGeneration=0;
    QJsonArray swipeSamples;
    QVariantList currentRows, currentBackgrounds;
    bool currentGrid=false;
};
static QQuickItem *findVisualItem(QQuickItem *root,const QString &name) {
    if(!root || !root->isVisible()) return nullptr;
    if(root->objectName()==name) return root;
    for(auto *child:root->childItems()){
        if(auto *found=findVisualItem(child,name))return found;
    }
    return nullptr;
}
// Find the genuine text item owned by the stock PageHeader. The header's
// public text alias is not itself text geometry, and we never substitute
// a separately painted title or infer a title from a route.
static QQuickItem *findStockHeaderText(QQuickItem *root,const QString &text){
    if(!root||!root->isVisible())return nullptr;
    if(root->property("text").toString()==text&&root->property("font").canConvert<QFont>()
        && root->property("contentWidth").isValid())return root;
    for(auto *child:root->childItems())if(auto *found=findStockHeaderText(child,text))return found;
    return nullptr;
}
// Native intrinsic measurement probes are deliberately not visible.
// Read the real stock Label child, not a substitute font or layout.
static QQuickItem *findIntrinsicStockText(QQuickItem *root,const QString &text){
    if(!root)return nullptr;
    if(root->property("text").toString()==text&&root->property("font").canConvert<QFont>()
        &&root->property("contentWidth").isValid())return root;
    for(auto *child:root->childItems())if(auto *found=findIntrinsicStockText(child,text))return found;
    return nullptr;
}
// Validate native passive paint before acknowledging the displayed Rust
// scene. The admitted semantic title reserve stays exact; actual stock font
// and shell must fit without borrowing active body space.
static bool verifyStockPageHeader(QQuickItem *root,const QVariantMap &row,const QVariantMap &scrollPort,int viewWidth,int viewHeight){
    auto *reserve=findVisualItem(root,QStringLiteral("native-text-")+row.value("node").toString());
    const auto r=row.value("rect").toList();
    if(!reserve||r.size()!=4)return false;
    const auto bounds=reserve->mapRectToScene(QRectF(0,0,reserve->width(),reserve->height()));
    if(bounds.isEmpty()||qAbs(bounds.x()-r[0].toDouble())>0.1||qAbs(bounds.y()-r[1].toDouble())>0.1
        ||qAbs(bounds.width()-r[2].toDouble())>0.1||qAbs(bounds.height()-r[3].toDouble())>0.1)return false;
    const auto text=row.value("label").toString();
    auto *header=findVisualItem(reserve,QStringLiteral("native-stock-header-")+row.value("node").toString());
    auto *title=findStockHeaderText(header,text);
    const auto ax=header?QAccessible::queryAccessibleInterface(header):nullptr;
    const auto port=scrollPort.value("rect").toList();
    if(!title||!header||!reserve->property("nativeStockPageHeader").toBool()
        ||!QString::fromLatin1(header->metaObject()->className()).contains("PageHeader")
        ||!ax||ax->role()!=QAccessible::Heading||ax->text(QAccessible::Name)!=text
        ||port.size()!=4||!QRectF(0,0,viewWidth,viewHeight).contains(bounds)){
        qCritical()<<"stock native PageHeader semantic/AX admission failed"<<text;return false;
    }
    const QFont font=title->property("font").value<QFont>();
    const QFontMetricsF metrics(font);
    const auto actual=title->mapRectToScene(QRectF(0,0,title->width(),title->height()));
    const auto shell=header->mapRectToScene(QRectF(0,0,header->width(),header->height()));
    const double glyphW=qMax(metrics.horizontalAdvance(text),title->property("contentWidth").toDouble());
    const double glyphH=qMax(metrics.height(),title->property("contentHeight").toDouble());
    const QRectF glyph(actual.center().x()-glyphW/2,actual.center().y()-glyphH/2,glyphW,glyphH);
    if(font.pixelSize()<=0||title->property("truncated").toBool()
        ||!bounds.adjusted(-0.5,-0.5,0.5,0.5).contains(glyph)
        ||qAbs(actual.center().x()-viewWidth/2.)>1.0
        ||shell.bottom()>port[1].toDouble()+0.5){
        qCritical()<<"actual stock PageHeader glyph or shell outside admitted reserve"<<text<<glyph<<bounds<<shell;return false;
    }
    qInfo()<<"native stock PageHeader fits"<<text<<bounds<<"glyph"<<glyph<<"shell"<<shell
        <<"font"<<font.styleName()<<font.pixelSize()<<"body top"<<port[1].toDouble();
    return true;
}
// Inspect the independently fetched upstream calculator's actual key objects;
// no upstream code or state is embedded in this runner.
static QQuickItem *findOriginalKey(QQuickItem *root,const QString &operation) {
    if (!root || !root->isVisible()) return nullptr;
    if (root->property("operation").toString()==operation) return root;
    for (auto *child:root->childItems())
        if (auto *found=findOriginalKey(child,operation)) return found;
    return nullptr;
}
int runExactNativePair(int argc,char **argv,const std::function<QVariantMap(QQmlEngine*)> &appFactories){
    // This reference process serializes QML updates and software frame swaps
    // on the GUI thread, so its presented revision cannot race a newer scene.
    qputenv("QSG_RENDER_LOOP","basic");
    QGuiApplication app(argc,argv);
    const auto args=app.arguments();
    PairBridge bridge;
    QQuickView view;
    view.setColor(Qt::black);
    view.setResizeMode(QQuickView::SizeRootObjectToView);
    const QString sizeSpec=qEnvironmentVariable("EXACT_WATCH_REFERENCE_SIZE", "240x240");
    const QString shapeSpec=qEnvironmentVariable("EXACT_WATCH_REFERENCE_SHAPE", "square");
    const auto dimensions=sizeSpec.split('x');
    bool widthOk=false,heightOk=false;
    const QSize expectedScreen(dimensions.value(0).toInt(&widthOk), dimensions.value(1).toInt(&heightOk));
    if(dimensions.size()!=2 || !widthOk || !heightOk || expectedScreen.width()<=0 || expectedScreen.height()<=0) return 12;
    view.resize(expectedScreen);
    auto *screen=QGuiApplication::primaryScreen();
    if(!screen){qCritical()<<"native desktop screen unavailable";return 11;}
    qInfo()<<"native screen"<<screen->size()<<screen->availableSize()<<"DPR"<<screen->devicePixelRatio()<<"DPI"<<screen->logicalDotsPerInch();
    if(screen->availableSize()!=expectedScreen || screen->devicePixelRatio()!=1.0){qCritical()<<"reference screen does not match requested physical pixel dimensions/DPR"<<expectedScreen;return 12;}
    // Query the real qml-asteroid singleton from the same QML engine, not a
    // replacement or fabricated property. The hosted lab installs the pinned
    // machine configuration only in its ephemeral runner.
    QQmlComponent profile(view.engine());
    profile.setData("import QtQml\nimport org.asteroid.utils\nQtObject { property bool roundDisplay: DeviceSpecs.hasRoundScreen; property int flatTire: DeviceSpecs.flatTireHeight; property real borderGestureWidth: DeviceSpecs.borderGestureWidth }", QUrl());
    std::unique_ptr<QObject> facts(profile.create());
    if(!facts){qCritical()<<profile.errors();return 16;}
    const bool expectedRound=shapeSpec=="round" || shapeSpec.startsWith("flat-tire:");
    const int expectedFlat=shapeSpec.startsWith("flat-tire:")?shapeSpec.section(':',1,1).toInt():0;
    if(facts->property("roundDisplay").toBool()!=expectedRound || facts->property("flatTire").toInt()!=expectedFlat){
        qCritical()<<"native toolkit device profile disagrees with the requested layout"<<shapeSpec;return 16;
    }
    qInfo()<<"toolkit DeviceSpecs"<<facts->property("roundDisplay").toBool()<<facts->property("flatTire").toInt()<<facts->property("borderGestureWidth").toDouble()<<"host layout shape"<<shapeSpec;
    // Rounded corners are a separate explicit host capability; DeviceSpecs
    // does not report their radius. The native raw frame remains unmasked.
    QString output, expected;
    QStringList actions;
    int nextAction=0, scrollBottomAttempts=0;
    bool original=false, originalCalculator=false, captureScheduled=false, originalActionPending=false;
    bool grid=false;
    const bool reservationLab=qEnvironmentVariableIntValue("EXACT_WATCH_LAB_GESTURES")==1;
    bool reservationVerified=false;
    const int boundary=qRound(expectedScreen.width()*facts->property("borderGestureWidth").toDouble());
    if(args.size()==4 && args[1]=="--original"){
        original=true;output=args[3];
        view.setSource(QUrl::fromLocalFile(args[2]));
    } else if(args.size()>=5 && args[1]=="--original-calculator"){
        original=true;originalCalculator=true;output=args[3];expected=args[4];
        actions=args.mid(5);
        view.setSource(QUrl::fromLocalFile(args[2]));
    } else if((args.size()>=5 && args[1]=="--exact")
              || (args.size()>=6 && (args[1]=="--exact-grid"||args[1]=="--exact-scroll"||args[1]=="--exact-adaptive"))) {
        output=args[4];
        grid=args[1]!="--exact";
        if(grid) { expected=args[5];actions=args.mid(6); }
        else actions=args.mid(5);
        view.rootContext()->setContextProperty("pairBridge",&bridge);
        const auto factories=appFactories?appFactories(view.engine()):QVariantMap{};
        view.rootContext()->setContextProperty("pairAppNativeViewFactories",factories);
        // An applied action can stage the same scene token (e.g. clearing zero).
        // Request a real frame for each staged presentation, not each distinct token.
        QObject::connect(&bridge,&PairBridge::changed,&view,[&view]{ view.update(); });
        QObject::connect(&bridge.process,&QProcess::readyReadStandardOutput,&bridge,&PairBridge::receive);
        QObject::connect(&bridge.process,&QProcess::readyReadStandardError,&app,[&bridge]{
            qInfo().noquote()<<QString::fromUtf8(bridge.process.readAllStandardError());
        });
        QObject::connect(&bridge.process,&QProcess::errorOccurred,&app,[&app]{app.exit(6);});
        QObject::connect(&bridge.process,&QProcess::finished,&app,[&app](int code){ if(code) app.exit(7);});
        bridge.process.setProcessChannelMode(QProcess::SeparateChannels);
        view.setSource(QUrl(QStringLiteral("qrc:/pairs/native/ExactNativePair.qml")));
        if(view.status()!=QQuickView::Ready||!view.rootObject())return 2;
        const QColor stockForeground=view.rootObject()->property("stockForeground").value<QColor>();
        if(!stockForeground.isValid()||stockForeground.alpha()!=255){
            qCritical()<<"native toolkit appearance unavailable";return 22;
        }
        const bool darkAppearance=stockForeground.lightnessF()>0.5;
        auto processEnv=QProcessEnvironment::systemEnvironment();
        processEnv.insert("EXACT_WATCH_NATIVE_APPEARANCE",darkAppearance?"dark":"light");
        const QFont nativeFont=view.rootObject()->property("stockLabelFont").value<QFont>();
        const QString metricEpoch=bridge.configureMetrics(nativeFont,view.devicePixelRatio(),stockForeground);
        processEnv.insert("EXACT_WATCH_QT_METRICS_EPOCH",metricEpoch);
        if(qgetenv("EXACT_WATCH_NATIVE_ADAPTIVE_METRICS_TRIAL")=="1"){
            auto *probe=qobject_cast<QQuickItem*>(view.rootObject()->property("stockAdaptiveRowProbe").value<QObject*>());
            auto *title=findIntrinsicStockText(probe,QStringLiteral("Ag"));
            if(!probe||!title||!QString::fromLatin1(probe->metaObject()->className()).contains("ListItem")){
                qCritical()<<"actual stock native ListItem metric probe unavailable";return 26;
            }
            const QFont font=title->property("font").value<QFont>();
            const QFontMetricsF metrics(font);
            const double row=probe->height(),glyph=metrics.height(),icon=probe->property("iconSize").toDouble();
            if(row<=0||glyph<=0||icon<0||!qIsFinite(row)||!qIsFinite(glyph)||!qIsFinite(icon)
                ||glyph>row||icon>row||font.pixelSize()<=0){
                qCritical()<<"invalid actual stock ListItem metrics"<<row<<glyph<<icon;return 26;
            }
            const auto offer=QJsonObject{{"generation",1},{"viewport",QJsonArray{view.width(),view.height()}},
                {"row_height",row},{"label_height",glyph},{"icon_height",icon}};
            processEnv.insert("EXACT_WATCH_NATIVE_ADAPTIVE_METRICS",QString::fromUtf8(QJsonDocument(offer).toJson(QJsonDocument::Compact)));
            qInfo().noquote()<<"actual stock ListItem native metrics"<<QString::fromUtf8(QJsonDocument(offer).toJson(QJsonDocument::Compact))
                <<"font"<<font.styleName()<<font.pixelSize();
        }
        QObject::connect(view.rootObject(),SIGNAL(stockLabelFontChanged()),&bridge,SLOT(invalidateMetrics()));
        QObject::connect(view.rootObject(),SIGNAL(stockForegroundChanged()),&bridge,SLOT(invalidateMetrics()));
        QObject::connect(view.screen(),&QScreen::logicalDotsPerInchChanged,&bridge,[&bridge]{bridge.invalidateMetrics();});
        QObject::connect(&view,&QQuickView::screenChanged,&bridge,[&bridge](QScreen*){bridge.invalidateMetrics();});

        qInfo()<<"native stock toolkit foreground"<<stockForeground.name()<<"shared appearance"<<(darkAppearance?"dark":"light");
        if(reservationLab){
            if(!grid || boundary<=0){qCritical()<<"invalid gesture reference profile";return 21;}
            processEnv.insert("EXACT_WATCH_LAB_GESTURE_BOUNDARY",QString::number(boundary));
        }
        bridge.process.setProcessEnvironment(processEnv);
        QStringList driverArgs{args[3],sizeSpec,shapeSpec};
        if(grid) driverArgs.append(args[1]=="--exact-scroll"?"scroll":(args[1]=="--exact-adaptive"?"adaptive":"grid"));
        bridge.process.start(args[2],driverArgs);
    } else return 1;
    if(view.status()!=QQuickView::Ready) return 2;
    if(reservationLab && !view.rootObject()->setProperty("reserveGestures",true)){
        qCritical()<<"could not enable native gesture reservation";return 21;
    }
    const auto capture=[&]{
        if (!expected.isEmpty()) {
            bool match=false;
            if(originalCalculator)
                match=view.rootObject()->property("displayText").toString()==expected;
            else
                for(const auto &item:bridge.rows()){
                    const auto row=item.toMap();
                    if((row.value("kind").toString()=="text" && row.value("label").toString()==expected)
                        || (grid && row.value("wide").toBool() && row.value("caption").toString()==expected)) match=true;
                    // A stock semantic list-row has an accessible name (e.g.
                    // machine plus status), distinct from its authored caption.
                    // Match the actual native object, not only shared row JSON.
                    if(grid && row.value("control_kind").toString()=="list-row"
                        && row.value("label").toString()==expected){
                        auto *item=findVisualItem(view.rootObject(),QStringLiteral("native-action-")+row.value("node").toString());
                        auto *iface=item?QAccessible::queryAccessibleInterface(item):nullptr;
                        if(item && item->isVisible() && iface && iface->role()==QAccessible::Button
                            && iface->text(QAccessible::Name)==expected){
                            QRectF visible(0,0,view.width(),view.height());
                            if(row.value("scrolling").toBool()){
                                const auto pr=bridge.scrollPort().value("rect").toList();
                                if(pr.size()!=4){qCritical()<<"native row clip unavailable";app.exit(14);return;}
                                visible=visible.intersected(QRectF(pr[0].toDouble(),pr[1].toDouble(),pr[2].toDouble(),pr[3].toDouble()));
                            }
                            const auto bounds=item->mapRectToScene(QRectF(0,0,item->width(),item->height()));
                            if(!bounds.isEmpty() && visible.contains(bounds)){
                                match=true;
                                qInfo()<<"verified fully visible native stock accessible row"<<expected<<bounds;
                            }
                        }
                    }
                }
            if(!match){qCritical()<<"native result mismatch, expected"<<expected;app.exit(14);return;}
            qInfo()<<"verified result"<<expected;
        }
        if(!original) qInfo()<<"native shared capture rows"<<QJsonDocument(QJsonArray::fromVariantList(bridge.rows())).toJson(QJsonDocument::Compact);
        if(view.rootObject()) qInfo()<<"capture root geometry"<<view.rootObject()->width()<<view.rootObject()->height()<<"children"<<view.rootObject()->childItems().size();
        const QImage image=view.grabWindow();
        if(image.size()!=expectedScreen){qCritical()<<"unexpected captured physical size"<<image.size();app.exit(18);return;}
        bool distinct=false;
        if(!image.isNull()){
            const QRgb first=image.pixel(0,0);
            for(int y=0;y<image.height()&&!distinct;++y) for(int x=0;x<image.width();++x) if(image.pixel(x,y)!=first){distinct=true;break;}
        }
        if(!distinct){qCritical()<<"uniform native frame refused";app.exit(10);return;}
        if(!original && grid){
            const auto luminance=[](QColor color){
                const auto channel=[](double c){return c<=0.04045?c/12.92:qPow((c+0.055)/1.055,2.4);};
                return 0.2126*channel(color.redF())+0.7152*channel(color.greenF())+0.0722*channel(color.blueF());
            };
            const auto distance=[](QColor a,QColor b){
                return qAbs(a.red()-b.red())+qAbs(a.green()-b.green())+qAbs(a.blue()-b.blue());
            };
            const auto probe=[&](QQuickItem *label,const QVariantMap &row,const QRect &reserve=QRect()){
                if(!label||!label->isVisible())return;
                const auto foreground=label->property("color").value<QColor>();
                if(!foreground.isValid())return;
                const auto area=reserve.isEmpty()?label->mapRectToScene(QRectF(0,0,label->width(),label->height())).toAlignedRect():reserve;
                QRect visible=image.rect();
                if(row.value("scrolling").toBool()){
                    const auto port=bridge.scrollPort().value("rect").toList();
                    if(port.size()!=4)return;
                    visible=visible.intersected(QRect(port[0].toInt(),port[1].toInt(),port[2].toInt(),port[3].toInt()));
                }
                if(area.isEmpty()||!visible.contains(area))return; // only fully exposed text
                QHash<QRgb,int> histogram;
                for(int y=area.top();y<=area.bottom();++y)for(int x=area.left();x<=area.right();++x)
                    ++histogram[image.pixel(x,y)];
                QColor dominant=foreground;
                int largest=0;
                for(auto it=histogram.cbegin();it!=histogram.cend();++it){
                    if(it.value()>largest){largest=it.value();dominant=QColor::fromRgb(it.key());}
                }
                // Account for a semantic label's alpha instead of comparing
                // uncomposited QColor channels to the bitmap.
                const double alpha=foreground.alphaF()*label->opacity();
                const auto mix=[&](double f,double b){return alpha*f+(1.-alpha)*b;};
                const QColor effective=QColor::fromRgbF(mix(foreground.redF(),dominant.redF()),
                    mix(foreground.greenF(),dominant.greenF()),mix(foreground.blueF(),dominant.blueF()));
                int inkPixels=0;
                for(auto it=histogram.cbegin();it!=histogram.cend();++it){
                    const QColor pixel=QColor::fromRgb(it.key());
                    if(distance(pixel,effective)<=48&&distance(pixel,dominant)>32)inkPixels+=it.value();
                }
                const double a=luminance(effective),b=luminance(dominant);
                const double ratio=(qMax(a,b)+0.05)/(qMin(a,b)+0.05);
                const auto record=QJsonObject{{"owner",row.value("node").toInt()},
                    {"kind",row.value("kind").toString()},{"text",label->property("text").toString()},
                    {"foreground",foreground.name(QColor::HexArgb)},{"effective_foreground",effective.name()},{"background",dominant.name()},
                    {"contrast",ratio},{"ink_pixels",inkPixels}};
                qInfo().noquote()<<"native visible caption contrast"<<QString::fromUtf8(QJsonDocument(record).toJson(QJsonDocument::Compact));
            };
            for(const auto &candidate:bridge.rows()){
                const auto row=candidate.toMap();
                if(row.value("kind").toString()=="text"){
                    auto *reserve=findVisualItem(view.rootObject(),QStringLiteral("native-text-")+row.value("node").toString());
                    if(row.value("native_page_header").toBool()&&reserve){
                        auto *header=findVisualItem(reserve,QStringLiteral("native-stock-header-")+row.value("node").toString());
                        auto *title=findStockHeaderText(header,row.value("label").toString());
                        probe(title,row,reserve->mapRectToScene(QRectF(0,0,reserve->width(),reserve->height())).toAlignedRect());
                    }else probe(reserve,row);
                }else{
                    for(const auto &entry:row.value("runs").toList()){
                        const auto run=entry.toMap();
                        probe(findVisualItem(view.rootObject(),QStringLiteral("native-caption-")+run.value("node").toString()),row);
                    }
                }
            }
        }
        app.exit(image.save(output,"PNG")?0:3);
    };
    const auto click=[&](QQuickItem *item,const QString &label,bool keyboard=false,bool touch=false) {
        if (!item || !item->isVisible() || item->width()<=0 || item->height()<=0){
            qCritical()<<"missing native target"<<label;app.exit(9);return;
        }
        const QPointF local=item->mapToScene(QPointF(item->width()/2,item->height()/2));
        if(local.x()<0 || local.y()<0 || local.x()>=view.width() || local.y()>=view.height()){
            qCritical()<<"native target outside viewport"<<label<<local;app.exit(15);return;
        }
        qInfo()<<"native target"<<label<<local<<"rect"<<item->mapRectToScene(QRectF(0,0,item->width(),item->height()));
        if(keyboard){
            item->forceActiveFocus(Qt::TabFocusReason);
            if(!item->hasActiveFocus()){qCritical()<<"native keyboard focus refused"<<label;app.exit(19);return;}
            QTest::keyClick(&view,Qt::Key_Return);qInfo()<<"native keyboard action"<<label;
        } else if(touch){
            static auto *device=QTest::createTouchDevice(QInputDevice::DeviceType::TouchScreen);
            QTest::touchEvent(&view,device).press(0,local.toPoint(),&view);
            QTest::touchEvent(&view,device).release(0,local.toPoint(),&view);
            qInfo()<<"native synthetic touch action"<<label;
        } else QTest::mouseClick(&view,Qt::LeftButton,Qt::NoModifier,local.toPoint(),20);
    };
    const auto scheduleCapture=[&]{
        if(captureScheduled)return;
        captureScheduled=true;
        QTimer::singleShot(100,&app,capture);
    };
    QObject::connect(&view,&QQuickView::frameSwapped,&app,[&]{
        if(!original){
            QJsonArray mounts;
            for(const auto &entry:bridge.rows()){
                const auto row=entry.toMap();
                // Wait for the native Qt SVG decoder to complete; a scene
                // cannot be acknowledged with a missing canonical glyph.
                const auto verifyVector=[&](const QString &name)->int{
                    auto *image=findVisualItem(view.rootObject(),name);
                    if(!image)return 0;
                    if(image->property("nativeGlyphReady").toBool())return 1;
                    return image->property("status").toInt()==3?-1:0;
                };
                if(row.value("kind").toString()=="icon"&&!row.value("svg").toString().isEmpty()){
                    int ready=verifyVector(QStringLiteral("native-passive-icon-")+row.value("node").toString());
                    if(ready<0){qCritical()<<"native canonical passive icon decode refused";app.exit(26);return;}
                    if(!ready)return;
                }
                for(const auto &spec:row.value("icons").toList()){
                    const auto glyph=spec.toMap();if(glyph.value("svg").toString().isEmpty())continue;
                    int ready=verifyVector(QStringLiteral("native-icon-")+glyph.value("node").toString());
                    if(ready<0){qCritical()<<"native canonical row icon decode refused";app.exit(26);return;}
                    if(!ready)return;
                }
                if(row.value("native_page_header").toBool()&&!verifyStockPageHeader(view.rootObject(),row,bridge.scrollPort(),view.width(),view.height())){
                    qCritical()<<"native chrome paint admission failed before acknowledgement";app.exit(26);return;
                }
                if(row.value("kind").toString()!="native-view")continue;
                auto *mount=findVisualItem(view.rootObject(),QStringLiteral("native-view-")+row.value("node").toString());
                if(!mount || !mount->property("providerReady").toBool()){
                    qCritical()<<"registered native child did not mount";app.exit(29);return;
                }
                const auto r=row.value("rect").toList();
                const auto measured=mount->mapRectToScene(QRectF(0,0,mount->width(),mount->height()));
                if(r.size()!=4 || qAbs(measured.x()-r[0].toDouble())>0.1 || qAbs(measured.y()-r[1].toDouble())>0.1
                    || qAbs(measured.width()-r[2].toDouble())>0.1 || qAbs(measured.height()-r[3].toDouble())>0.1){
                    qCritical()<<"native child geometry mismatch"<<measured<<r;app.exit(29);return;
                }
                mounts.append(QJsonObject{{"node",row.value("node").toInt()},{"generation",row.value("generation").toInt()}});
            }
            bridge.acknowledge(mounts);return;
        }
        if(captureScheduled || originalActionPending)return;
        if(nextAction<actions.size()){
            originalActionPending=true;
            const auto label=actions[nextAction++];
            // The next input follows an actual frame from the previous input.
            QTimer::singleShot(0,&app,[&,label]{
                if (label == "Toggle sign") {
                    const QPoint point(view.width()/2, view.height()/8);
                    qInfo()<<"native pointer target"<<label<<point;
                    QTest::mouseClick(&view,Qt::LeftButton,Qt::NoModifier,point,20);
                } else {
                    click(findOriginalKey(view.rootObject(),label),label);
                }
                originalActionPending=false;
                view.update();
            });
        } else scheduleCapture();
    });
    bool waiting=false, nativeDragInProgress=false;
    std::function<void()> driveExact;
    driveExact=[&]{
        if(waiting || captureScheduled || nativeDragInProgress || bridge.nativeMotionActive() || !bridge.presentationAcknowledged()) return;
        if(nextAction<actions.size()){
            auto label=actions[nextAction];
            if(label.startsWith("wait:")){
                bool ok=false;
                const int ms=label.mid(5).toInt(&ok);
                if(!ok || ms<0 || ms>5000){app.exit(23);return;}
                ++nextAction;
                waiting=true;
                QTimer::singleShot(ms,&app,[&]{waiting=false;driveExact();});
                return;
            }
            if(label=="scroll:bottom"||label=="scroll:top"||label=="scroll:bottom-normal"||label=="scroll:top-normal"){
                const bool normal=label.endsWith("-normal");
                const bool toBottom=label.startsWith("scroll:bottom");
                const auto port=bridge.scrollPort(); const auto r=port.value("rect").toList();
                if(r.size()!=4){qCritical()<<"no admitted native scroll port";app.exit(27);return;}
                const double maximum=qMax(0.,port.value("content_height").toDouble()-r[3].toDouble());
                const double offset=port.value("offset").toDouble();
                if(toBottom ? offset>=maximum-1. : offset<=1.){
                    ++nextAction;scrollBottomAttempts=0;
                    qInfo()<<(toBottom?"native scroll reached bottom":"native scroll reached top")<<offset<<"maximum"<<maximum;
                    QTimer::singleShot(0,&app,[&]{driveExact();});return;
                }
                if(++scrollBottomAttempts>5){qCritical()<<"native kinetic scroll failed to reach requested edge"<<offset<<maximum;app.exit(27);return;}
                const QPoint a(r[0].toInt()+r[2].toInt()/2,r[1].toInt()+r[3].toInt()*(toBottom?0.86:0.16));
                const QPoint b(a.x(),r[1].toInt()+r[3].toInt()*(toBottom?0.16:0.86));
                const bool paced=qgetenv("EXACT_WATCH_CONTOUR_PROFILE")=="1";
                nativeDragInProgress=paced;
                QTest::mousePress(&view,Qt::LeftButton,Qt::NoModifier,a,10);
                const int steps=normal?18:6,stepDelay=normal?20:12;
                QElapsedTimer dragClock;dragClock.start();
                qint64 previousMs=0;
                for(int i=1;i<=steps;++i){
                    int eventDelta=stepDelay;
                    if(paced){
                        // Qt 6 QWindow QTest mouse delay advances simulated
                        // event timestamps only, not real elapsed time. Let
                        // the real native event loop run to each monotonic
                        // deadline (no catch-up burst) and keep timestamps coherent.
                        const qint64 target=previousMs+stepDelay;
                        while(true){
                            const qint64 remaining=target-dragClock.elapsed();
                            if(remaining<=0)break;
                            QTest::qWait(int(qMin<qint64>(remaining,5)));
                        }
                        const qint64 actualMs=dragClock.elapsed();
                        eventDelta=int(qMax<qint64>(1,actualMs-previousMs));
                        previousMs=actualMs;
                    }
                    QTest::mouseMove(&view,a+(b-a)*i/steps,eventDelta);
                    if(paced){
                        auto *portItem=findVisualItem(view.rootObject(),QStringLiteral("native-scroll-port"));
                        if(!portItem){qCritical()<<"paced native pointer gesture lost scroll viewport";app.exit(31);return;}
                        qInfo()<<"actual paced native pointer sample"<<i<<"elapsed_ms"<<dragClock.elapsed()
                            <<"event_delta_ms"<<eventDelta<<"content_y"<<portItem->property("contentY").toDouble();
                    }
                }
                QTest::mouseRelease(&view,Qt::LeftButton,Qt::NoModifier,b,paced?int(qMax<qint64>(1,dragClock.elapsed()-previousMs)):10);
                const auto actualMs=dragClock.elapsed();
                if(paced && actualMs<qint64(steps)*stepDelay){qCritical()<<"native pointer gesture elapsed less than requested real pace";app.exit(31);return;}
                nativeDragInProgress=false;
                qInfo()<<"actual native scroll drag"<<a<<b<<"pace"<<(normal?"normal":"fast")<<"actual_ms"<<actualMs;
                if(paced)QTimer::singleShot(0,&app,[&]{driveExact();});
                return;
            }
            if(label=="swipe:left"||label=="swipe:right"){
                ++nextAction;
                const bool left=label=="swipe:left";
                const QPoint a(view.width()*(left?0.77:0.23),view.height()/2);
                const QPoint b(view.width()*(left?0.23:0.77),view.height()/2);
                QTest::mousePress(&view,Qt::LeftButton,Qt::NoModifier,a,20);
                for(int i=1;i<=8;++i) QTest::mouseMove(&view,a+(b-a)*i/8,20);
                QTest::mouseRelease(&view,Qt::LeftButton,Qt::NoModifier,b,20);
                qInfo()<<"native synthetic pointer swipe"<<label<<a<<b;
                return;
            }
            const bool keyboard=label.startsWith("keyboard:");
            const bool touch=label.startsWith("touch:");
            if(keyboard) label=label.mid(9);
            if(touch) label=label.mid(6);
            const auto rows=bridge.rows();
            QVariantMap chosen;
            for(const auto &candidate: rows){
                const auto row=candidate.toMap();
                if(row.value("kind").toString()!="text" && row.value("kind").toString()!="icon" && row.value("label").toString()==label){chosen=row;break;}
            }
            if(chosen.isEmpty() && (label=="." || label=="<" || label=="C")){
                // Compact profile exposes the same shared semantic command on
                // its Edit page; click the actually visible native navigator.
                for(const auto &candidate:rows){const auto row=candidate.toMap();if(row.value("label").toString()=="Edit"){chosen=row;break;}}
                if(chosen.isEmpty()){qCritical()<<"missing compact editor navigator"<<label;app.exit(8);return;}
                const QString name=QStringLiteral("native-action-")+chosen.value("node").toString();
                click(findVisualItem(view.rootObject(),name),"Edit");return;
            }
            if(chosen.isEmpty()){qCritical()<<"missing native semantic target"<<label;app.exit(8);return;}
            ++nextAction;
            const QString name=QStringLiteral("native-action-")+chosen.value("node").toString();
            click(findVisualItem(view.rootObject(),name),label,keyboard,touch);
            return;
        }
        scheduleCapture();
    };
    QObject::connect(&bridge,&PairBridge::acknowledged,&app,[&](const QString &token){
        if(token!=bridge.token()) return;
        if(view.title()!=bridge.documentTitle()){
            view.setTitle(bridge.documentTitle());
            qInfo()<<"native document title"<<view.title();
        }
        if(grid){
            // A genuine kinetic scroll may be ahead of the just-acknowledged
            // Rust sample. Validate native row projection against actual
            // native contentY during motion; the final settled frame must
            // strictly agree with the shared offset as before.
            const auto scrollOffset=[&](const QVariantMap &port)->double{
                if(bridge.nativeMotionActive()){
                    auto *nativePort=findVisualItem(view.rootObject(),QStringLiteral("native-scroll-port"));
                    if(!nativePort){qCritical()<<"native motion lost its scroll viewport";app.exit(27);return -1.;}
                    return nativePort->property("contentY").toDouble();
                }
                return port.value("offset").toDouble();
            };
            if(bridge.nativeMotionActive()&&bridge.scrollPort().value("contour").toBool())
                qInfo()<<"actual native kinetic offset"<<scrollOffset(bridge.scrollPort())<<"acknowledged shared sample"<<bridge.scrollPort().value("offset").toDouble();
            unsigned actions=0, accessible=0;
            for(const auto &candidate:bridge.rows()){
                const auto row=candidate.toMap();
                if(row.value("kind").toString()=="text"){
                    auto *label=findVisualItem(view.rootObject(),QStringLiteral("native-text-")+row.value("node").toString());
                    const auto r=row.value("rect").toList();
                    if(!label||r.size()!=4){qCritical()<<"missing native passive readout";app.exit(26);return;}
                    const auto bounds=label->mapRectToScene(QRectF(0,0,label->width(),label->height()));
                    double x=r[0].toDouble(),y=r[1].toDouble();QRectF visible(0,0,view.width(),view.height());
                    if(row.value("scrolling").toBool()){
                        const auto port=bridge.scrollPort();const auto pr=port.value("rect").toList();
                        if(pr.size()!=4){app.exit(26);return;}
                        x+=pr[0].toDouble();y+=pr[1].toDouble()-scrollOffset(port);
                        visible=visible.intersected(QRectF(pr[0].toDouble(),pr[1].toDouble(),pr[2].toDouble(),pr[3].toDouble()));
                    }
                    if(bounds.isEmpty()||qAbs(bounds.x()-x)>0.1||qAbs(bounds.y()-y)>0.1
                        ||qAbs(bounds.width()-r[2].toDouble())>0.1||qAbs(bounds.height()-r[3].toDouble())>0.1){
                        qCritical()<<"native passive readout geometry mismatch"<<row.value("label").toString()<<bounds<<r;app.exit(26);return;
                    }
                    if(row.value("native_page_header").toBool()){
                        if(!verifyStockPageHeader(view.rootObject(),row,bridge.scrollPort(),view.width(),view.height())){app.exit(26);return;}
                        continue;
                    }
                    if(visible.contains(bounds)){
                        const auto font=label->property("font").value<QFont>();
                        const auto measured=row.value("font_size").toDouble();
                        if(measured<=0||font.pixelSize()!=qRound(measured)||label->property("truncated").toBool()
                            ||label->property("contentWidth").toDouble()>label->width()+1
                            ||label->property("contentHeight").toDouble()>label->height()+1){
                            qCritical()<<"native fully visible passive glyph does not fit resolved shared paragraph"<<row.value("label").toString()
                                <<bounds<<"content"<<label->property("contentWidth")<<label->property("contentHeight")<<"font"<<font.pixelSize()<<"resolved"<<measured;
                            app.exit(26);return;
                        }
                        qInfo()<<"native fully visible passive glyph fits resolved shared paragraph"<<row.value("label").toString()
                            <<bounds<<"content"<<label->property("contentWidth")<<label->property("contentHeight")<<"font"<<font.pixelSize();
                        if(row.value("heading").toBool() && !row.value("scrolling").toBool() && row.value("alignment").toInt()==2){
                            const double error=qAbs(bounds.center().x()-view.width()/2.);
                            if(error>1.0){qCritical()<<"native authored centered title is off physical display center"<<row.value("label").toString()<<error;app.exit(26);return;}
                            qInfo()<<"actual centered native title"<<row.value("label").toString()<<bounds<<"center error logical points"<<error;
                        }
                    }
                    continue;
                }
                if(row.value("kind").toString()=="icon"){
                    auto *icon=findVisualItem(view.rootObject(),QStringLiteral("native-passive-icon-")+row.value("node").toString());
                    const auto r=row.value("rect").toList();
                    const bool vector=!row.value("svg").toString().isEmpty();
                    const bool glyphOk=icon && (vector?(icon->property("canonicalAssetName").toString()==row.value("asset").toString()
                        && icon->property("nativeGlyphReady").toBool()):icon->property("name").toString()==row.value("asset").toString());
                    if(!glyphOk || r.size()!=4){
                        qCritical()<<"missing actual native passive icon";app.exit(26);return;
                    }
                    auto bounds=icon->mapRectToScene(QRectF(0,0,icon->width(),icon->height()));
                    double x=r[0].toDouble(),y=r[1].toDouble();
                    if(row.value("scrolling").toBool()){
                        const auto port=bridge.scrollPort();const auto clip=port.value("rect").toList();
                        if(clip.size()!=4){app.exit(26);return;}
                        x+=clip[0].toDouble();y+=clip[1].toDouble()-scrollOffset(port);
                    }
                    auto *iface=QAccessible::queryAccessibleInterface(icon);
                    if(bounds.isEmpty()||qAbs(bounds.x()-x)>0.1||qAbs(bounds.y()-y)>0.1
                        ||qAbs(bounds.width()-r[2].toDouble())>0.1||qAbs(bounds.height()-r[3].toDouble())>0.1
                        ||(iface && (iface->role()==QAccessible::Button || !iface->text(QAccessible::Name).isEmpty()))){
                        qCritical()<<"native stock passive icon geometry or AX mismatch"<<bounds<<r;app.exit(26);return;
                    }
                    qInfo()<<"native stock decorative icon fits"<<row.value("asset").toString()<<bounds;
                    continue;
                }
                if(row.value("kind").toString()=="native-view"){
                    // Fixture-specific verification stays here, outside the
                    // reusable native provider admission and acknowledgement.
                    if(row.value("tag").toString()!="local-s5-watch-watch-status")continue;
                    auto *child=findVisualItem(view.rootObject(),QStringLiteral("native-action-")+row.value("node").toString());
                    auto *iface=child?QAccessible::queryAccessibleInterface(child):nullptr;
                    if(!iface || iface->role()!=QAccessible::Button || iface->text(QAccessible::Name)!=row.value("label").toString()){
                        qCritical()<<"native fixture accessibility mismatch";app.exit(29);return;
                    }
                    if(child->property("text").toString()!=row.value("props").toMap().value("status").toString()){
                        qCritical()<<"native fixture property did not update from shared plan";app.exit(29);return;
                    }
                    qInfo()<<"actual mounted native child"<<row.value("tag").toString()<<row.value("props").toMap();
                    continue;
                }
                const auto name=QStringLiteral("native-action-")+row.value("node").toString();
                auto *item=findVisualItem(view.rootObject(),name);
                const auto r=row.value("rect").toList();
                if(!item || r.size()!=4){qCritical()<<"missing projected native key"<<name;app.exit(20);return;}
                const auto native=item->mapRectToScene(QRectF(0,0,item->width(),item->height()));
                double expectedX=r[0].toDouble(),expectedY=r[1].toDouble();
                if(row.value("scrolling").toBool()){
                    const auto port=bridge.scrollPort(); const auto pr=port.value("rect").toList();
                    if(pr.size()!=4){app.exit(27);return;}
                    expectedX+=pr[0].toDouble();
                    expectedY+=pr[1].toDouble()-scrollOffset(port);
                }
                if(qAbs(native.x()-expectedX)>0.1 || qAbs(native.y()-expectedY)>0.1 || qAbs(native.width()-r[2].toDouble())>0.1 || qAbs(native.height()-r[3].toDouble())>0.1 || native.width()<40 || native.height()<32){
                    qCritical()<<"native key geometry differs from the safe shared scene"<<name<<native<<r;app.exit(20);return;
                }
                if(row.value("control_kind").toString()=="list-row" && !(row.value("icons").toList().size()==1 && row.value("icons").toList().first().toMap().value("slot").toString()=="atomic")){
                    const auto accessible=QAccessible::queryAccessibleInterface(item);
                    if(item->property("nativeControlKind").toString()!="list-row" ||
                        !QString::fromLatin1(item->metaObject()->className()).contains("ListRow") ||
                        !accessible || accessible->role()!=QAccessible::Button ||
                        accessible->text(QAccessible::Name)!=row.value("label").toString()){
                        qCritical()<<"native stock ListRow ownership/AX mismatch";app.exit(26);return;
                    }
                    qInfo()<<"native stock ListRow fits"<<row.value("label").toString()<<native;
                }
                // The owner remains the sole actionable native hit target.
                // Atomic glyph geometry belongs to the real stock IconButton,
                // while composite passive accessories preserve Exact boxes.
                for(const auto &entry:row.value("icons").toList()){
                    const auto iconSpec=entry.toMap();
                    if(iconSpec.value("slot").toString()=="atomic"){
                        const auto accessible=QAccessible::queryAccessibleInterface(item);
                        if(row.value("icons").toList().size()!=1 ||
                            item->property("nativeControlKind").toString()!="atomic-icon" ||
                            !QString::fromLatin1(item->metaObject()->className()).contains("IconButton") ||
                            item->property("iconName").toString()!=iconSpec.value("asset").toString() ||
                            !accessible || accessible->role()!=QAccessible::Button ||
                            accessible->text(QAccessible::Name)!=row.value("label").toString()){
                            qCritical()<<"native stock atomic icon ownership/AX mismatch";
                            app.exit(26);return;
                        }
                        qInfo()<<"native stock atomic icon fits"<<iconSpec.value("asset").toString()<<native;
                        continue;
                    }
                    auto *icon=findVisualItem(item,QStringLiteral("native-icon-")+iconSpec.value("node").toString());
                    const auto ir=iconSpec.value("rect").toList();
                    const bool vector=!iconSpec.value("svg").toString().isEmpty();
                    const auto glyphOk=icon && (vector?(icon->property("canonicalAssetName").toString()==iconSpec.value("asset").toString()
                        && icon->property("nativeGlyphReady").toBool()):icon->property("name").toString()==iconSpec.value("asset").toString());
                    const auto position=icon?item->mapFromScene(icon->mapToScene(QPointF(0,0))):QPointF();
                    if(!glyphOk || ir.size()!=4 || qAbs(position.x()-ir[0].toDouble())>0.1 || qAbs(position.y()-ir[1].toDouble())>0.1
                        || qAbs(icon->width()-ir[2].toDouble())>0.1 || qAbs(icon->height()-ir[3].toDouble())>0.1){
                        qCritical()<<"native measured icon geometry or glyph provenance mismatch"<<iconSpec.value("asset").toString();app.exit(26);return;
                    }
                    if(vector)qInfo()<<"actual native Qt Image decoded canonical Exact vector"<<iconSpec.value("asset").toString();
                    qInfo()<<"native icon fits"<<iconSpec.value("asset").toString()<<icon->mapRectToScene(QRectF(0,0,icon->width(),icon->height()));
                }
                // Actual native glyph dimensions, not merely shared metadata.
                for(const auto &entry:row.value("runs").toList()){
                    const auto run=entry.toMap();
                    const auto captionName=QStringLiteral("native-caption-")+run.value("node").toString();
                    auto *label=findVisualItem(item,captionName);
                    const auto rr=run.value("rect").toList();
                    if(!label || rr.size()!=4 || label->property("truncated").toBool()
                        || label->property("contentWidth").toDouble()>label->width()+1
                        || label->property("contentHeight").toDouble()>label->height()+1
                        || qAbs(label->width()-rr[2].toDouble())>0.1
                        || qAbs(label->height()-rr[3].toDouble())>0.1){
                        qCritical()<<"native caption does not fit actual shared bounds"<<captionName
                            <<"text"<<run.value("text").toString()<<"expected"<<rr
                            <<"item present"<<(label!=nullptr);
                        if(label) qCritical()<<"native caption actual"
                            <<label->mapRectToScene(QRectF(0,0,label->width(),label->height()))
                            <<"content"<<label->property("contentWidth")<<label->property("contentHeight")
                            <<"truncated"<<label->property("truncated")<<"font"<<label->property("font");
                        app.exit(26);return;
                    }
                    qInfo()<<"native caption fits"<<run.value("text").toString()
                        <<label->mapRectToScene(QRectF(0,0,label->width(),label->height()))
                        <<"content"<<label->property("contentWidth").toDouble()<<label->property("contentHeight").toDouble();
                }
                ++actions;
                if(auto *iface=QAccessible::queryAccessibleInterface(item)){
                    if(iface->role()==QAccessible::Button && iface->text(QAccessible::Name)==row.value("label").toString()) ++accessible;
                }
            }
            for(const auto &entry:bridge.pageIndicators()){
                const auto page=entry.toMap();const auto r=page.value("rect").toList();
                auto *dots=findVisualItem(view.rootObject(),QStringLiteral("native-page-indicator-")+page.value("node").toString());
                if(!dots || r.size()!=4 || dots->property("dotNumber").toInt()!=page.value("count").toInt()
                    || dots->property("currentIndex").toInt()!=page.value("index").toInt()){
                    qCritical()<<"actual native page indicator differs from shared state";app.exit(28);return;
                }
                const auto native=dots->mapRectToScene(QRectF(0,0,dots->width(),dots->height()));
                if(qAbs(native.x()-r[0].toDouble())>0.1||qAbs(native.y()-r[1].toDouble())>0.1
                    ||qAbs(native.width()-r[2].toDouble())>0.1||qAbs(native.height()-r[3].toDouble())>0.1){
                    qCritical()<<"actual native page indicator bounds mismatch";app.exit(28);return;
                }
                qInfo()<<"native page indicator"<<dots->property("currentIndex").toInt()<<"/"<<dots->property("dotNumber").toInt()<<native;
            }
            qInfo()<<"native safe projected key rects"<<actions<<"accessible button names"<<accessible;
            if(accessible!=actions){qCritical()<<"native accessible buttons missing or misnamed";app.exit(20);return;}
            if(qgetenv("EXACT_WATCH_NATIVE_CHROME_TRIAL")=="1"||qgetenv("EXACT_WATCH_NATIVE_ADAPTIVE_METRICS_PROBE")=="1"){
                const auto port=bridge.scrollPort();const auto pr=port.value("rect").toList();
                auto *portItem=findVisualItem(view.rootObject(),QStringLiteral("native-scroll-port"));
                if(!portItem||pr.size()!=4){qCritical()<<"native chrome did not admit a real body port";app.exit(26);return;}
                const auto body=portItem->mapRectToScene(QRectF(0,0,portItem->width(),portItem->height()));
                if(qAbs(body.x()-pr[0].toDouble())>0.1||qAbs(body.y()-pr[1].toDouble())>0.1
                    ||qAbs(body.width()-pr[2].toDouble())>0.1||qAbs(body.height()-pr[3].toDouble())>0.1){
                    qCritical()<<"native chrome actual body differs from Rust geometry"<<body<<pr;app.exit(26);return;
                }
                unsigned fullRows=0;double fullRowsArea=0,minimumRowWidth=0,minimumRowHeight=0,maximumRowHeight=0;
                for(const auto &entry:bridge.rows()){
                    const auto row=entry.toMap();
                    if(!row.value("scrolling").toBool()||row.value("control_kind").toString()!="list-row")continue;
                    auto *item=findVisualItem(view.rootObject(),QStringLiteral("native-action-")+row.value("node").toString());
                    if(!item)continue;
                    const auto rect=item->mapRectToScene(QRectF(0,0,item->width(),item->height()));
                    if(!body.adjusted(-0.1,-0.1,0.1,0.1).contains(rect))continue;
                    ++fullRows;fullRowsArea+=rect.width()*rect.height();
                    minimumRowWidth=minimumRowWidth==0?rect.width():qMin(minimumRowWidth,rect.width());
                    minimumRowHeight=minimumRowHeight==0?rect.height():qMin(minimumRowHeight,rect.height());
                    maximumRowHeight=qMax(maximumRowHeight,rect.height());
                }
                const QJsonObject receipt{{"x",body.x()},{"y",body.y()},{"width",body.width()},{"height",body.height()},
                    {"full_rows",int(fullRows)},{"full_rows_area",fullRowsArea},{"min_full_row_width",minimumRowWidth},
                    {"min_full_row_height",minimumRowHeight},{"max_full_row_height",maximumRowHeight},
                    {"offset",port.value("offset").toDouble()}};
                qInfo().noquote()<<(qgetenv("EXACT_WATCH_NATIVE_ADAPTIVE_METRICS_PROBE")=="1"?"native adaptive metrics body receipt":"native chrome body receipt")<<QString::fromUtf8(QJsonDocument(receipt).toJson(QJsonDocument::Compact));
            }
        }
        if(reservationLab && !reservationVerified){
            const auto actual=view.rootObject()->property("nativeGestureBoundary").toInt();
            qInfo()<<"realized native toolkit gesture boundary"<<actual<<"expected"<<boundary
                   <<"root geometry"<<view.rootObject()->width()<<view.rootObject()->height();
            if(actual!=boundary){qCritical()<<"actual toolkit reservation geometry mismatch";app.exit(21);return;}
            const auto before=bridge.token();
            for(const auto &candidate:bridge.rows()){
                const auto row=candidate.toMap();
                const auto r=row.value("rect").toList();
                if(row.value("kind").toString()!="text" && row.value("kind").toString()!="icon" && (r.size()!=4 || r[0].toInt()<boundary || r[1].toInt()<boundary)){
                    qCritical()<<"app touch overlaps explicitly reserved native gesture strip";app.exit(22);return;
                }
            }
            const QPoint left(boundary/2, view.height()/2), top(view.width()/2,boundary/2);
            auto drag=[&](QPoint from,QPoint to,const QString &expected,int count){
                QTest::mousePress(&view,Qt::LeftButton,Qt::NoModifier,from,10);
                QTest::mouseMove(&view,to,10);
                QTest::mouseRelease(&view,Qt::LeftButton,Qt::NoModifier,to,10);
                return view.rootObject()->property("lastGesture").toString()==expected
                    && view.rootObject()->property("gestureReceipts").toInt()==count;
            };
            if(!drag(left,left+QPoint(boundary,0),"right",1) || !drag(top,top+QPoint(0,boundary),"down",2)
                || bridge.token()!=before){
                qCritical()<<"native gesture routing failed or mutated shared scene";app.exit(22);return;
            }
            qInfo()<<"actual native BorderGestureArea reserved left/top"<<boundary<<"right/down receipts"<<2;
            reservationVerified=true;
        }
        driveExact();
    });
    QTimer::singleShot(30000,&app,[&app]{app.exit(4);});
    view.show();
    int result=app.exec();
    if(bridge.process.state()!=QProcess::NotRunning){
        bridge.send({{"type","quit"}});
        bridge.process.closeWriteChannel();
        if(!bridge.process.waitForFinished(1000)){bridge.process.kill();bridge.process.waitForFinished();}
    }
    return result;
}
#ifndef EXACT_NATIVE_PAIR_EMBEDDED
int main(int argc,char **argv){return runExactNativePair(argc,argv,{});}
#endif
#include "main.moc"
