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
            same=a.value("node")==b.value("node") && a.value("generation")==b.value("generation") && a.value("kind")==b.value("kind");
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
    Q_PROPERTY(QVariantMap gesture READ gesture NOTIFY changed)
    Q_PROPERTY(bool grid READ grid NOTIFY changed)
public:
    QProcess process;
    QTimer wakeTimer;
    PairBridge() {
        wakeTimer.setSingleShot(true);
        QObject::connect(&wakeTimer,&QTimer::timeout,this,[this]{
            if(presentationAcknowledged() && !contactHeld && queuedAction.isEmpty()) {
                wakeInFlight=true;
                send({{"type","wake"},{"token",currentToken}});
            }
        });
    }
    bool presentationAcknowledged() const { return ready() && !wakeInFlight && !actionInFlight && acknowledgedSerial==sceneSerial; }
    QString token() const { return currentToken; }
    QVariantList rows() const { return currentRows; }
    QVariantList backgrounds() const { return currentBackgrounds; }
    QAbstractItemModel* rowModel() { return &rowsStable; }
    QVariantMap gesture() const { return currentGesture; }
    Q_INVOKABLE void contactBegin() { contactHeld=true; wakeTimer.stop(); }
    Q_INVOKABLE void contactEnd() {
        contactHeld=false;
        if(wakeAfter>=0 && presentationAcknowledged() && queuedAction.isEmpty() && swipeToken.isEmpty())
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
        if(queuedIdentity!=actionIdentity(request.value("node").toDouble(),request.value("generation").toDouble())){
            qCritical()<<"native semantic action changed before acknowledgment";QCoreApplication::exit(25);return;
        }
        request["token"]=currentToken;
        actionInFlight=true;
        send(request);
    }
    Q_INVOKABLE void press(const QString &token, double node, double generation) {
        submitAction(token,node,generation,{{"type","press"},{"node",node},{"generation",generation}});
    }
    Q_INVOKABLE void toggle(const QString &token, double node, double generation, bool checked) {
        submitAction(token,node,generation,{{"type","toggle"},{"node",node},{"generation",generation},{"checked",checked}});
    }
    void acknowledge() {
        if (!ready() || sceneSerial == sentSerial) return;
        sentSerial = sceneSerial;
        send({{"type","ack"},{"token",currentToken}});
    }
    void receive() {
        while (process.canReadLine()) {
            const auto line=process.readLine();
            const auto doc=QJsonDocument::fromJson(line);
            const auto v=doc.object();
            if(v.value("type")=="scene") {
                wakeTimer.stop();
                wakeInFlight=false;
                actionInFlight=false;
                currentToken=v.value("token").toString();
                wakeAfter=v.value("wake_after_ms").isDouble()?v.value("wake_after_ms").toInt():-1;
                currentRows=v.value("rows").toArray().toVariantList();
                rowsStable.replace(currentRows);
                const auto gestures=v.value("gestures").toArray();
                currentGesture=gestures.size()==1?gestures.at(0).toObject().toVariantMap():QVariantMap{};
                currentBackgrounds=v.value("backgrounds").toArray().toVariantList();
                currentGrid=v.value("grid").toBool();
                ++sceneSerial;
                emit changed();
            } else if(v.value("type")=="error") {
                qCritical() << v.value("message").toString(); QCoreApplication::exit(5);
            } else if(v.value("type")=="acked") {
                acknowledgedSerial=sceneSerial;
                const bool actionQueued=!queuedAction.isEmpty();
                flushAction();
                if(!actionQueued && wakeAfter>=0 && swipeToken.isEmpty() && !contactHeld) wakeTimer.start(qMax(1,wakeAfter));
                emit acknowledged(v.value("token").toString());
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
    QString currentToken;
    quint64 sceneSerial=0, sentSerial=0, acknowledgedSerial=0;
    int wakeAfter=-1;
    bool wakeInFlight=false, actionInFlight=false, contactHeld=false;
    QJsonObject queuedAction;
    QVariantMap queuedIdentity;
    NativeRowModel rowsStable;
    QVariantMap currentGesture;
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
// Inspect the independently fetched upstream calculator's actual key objects;
// no upstream code or state is embedded in this runner.
static QQuickItem *findOriginalKey(QQuickItem *root,const QString &operation) {
    if (!root || !root->isVisible()) return nullptr;
    if (root->property("operation").toString()==operation) return root;
    for (auto *child:root->childItems())
        if (auto *found=findOriginalKey(child,operation)) return found;
    return nullptr;
}
int main(int argc,char **argv){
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
    int nextAction=0;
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
              || (args.size()>=6 && args[1]=="--exact-grid")) {
        output=args[4];
        grid=args[1]=="--exact-grid";
        if(grid) { expected=args[5];actions=args.mid(6); }
        else actions=args.mid(5);
        view.rootContext()->setContextProperty("pairBridge",&bridge);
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
        if(reservationLab){
            if(!grid || boundary<=0){qCritical()<<"invalid gesture reference profile";return 21;}
            auto processEnv=QProcessEnvironment::systemEnvironment();
            processEnv.insert("EXACT_WATCH_LAB_GESTURE_BOUNDARY",QString::number(boundary));
            bridge.process.setProcessEnvironment(processEnv);
        }
        QStringList driverArgs{args[3],sizeSpec,shapeSpec};
        if(grid) driverArgs.append("grid");
        bridge.process.start(args[2],driverArgs);
        view.setSource(QUrl(QStringLiteral("qrc:/pairs/native/ExactNativePair.qml")));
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
        if(!original){bridge.acknowledge();return;}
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
    bool waiting=false;
    std::function<void()> driveExact;
    driveExact=[&]{
        if(waiting || captureScheduled || !bridge.presentationAcknowledged()) return;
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
                if(row.value("kind").toString()!="text" && row.value("label").toString()==label){chosen=row;break;}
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
        if(grid){
            unsigned actions=0, accessible=0;
            for(const auto &candidate:bridge.rows()){
                const auto row=candidate.toMap();
                if(row.value("kind").toString()=="text") continue;
                const auto name=QStringLiteral("native-action-")+row.value("node").toString();
                auto *item=findVisualItem(view.rootObject(),name);
                const auto r=row.value("rect").toList();
                if(!item || r.size()!=4){qCritical()<<"missing projected native key"<<name;app.exit(20);return;}
                const auto native=item->mapRectToScene(QRectF(0,0,item->width(),item->height()));
                if(qAbs(native.x()-r[0].toDouble())>0.1 || qAbs(native.y()-r[1].toDouble())>0.1 || qAbs(native.width()-r[2].toDouble())>0.1 || qAbs(native.height()-r[3].toDouble())>0.1 || native.width()<40 || native.height()<32){
                    qCritical()<<"native key geometry differs from the safe shared scene"<<name<<native<<r;app.exit(20);return;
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
                        qCritical()<<"native caption does not fit actual shared bounds"<<captionName;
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
            qInfo()<<"native safe projected key rects"<<actions<<"accessible button names"<<accessible;
            if(accessible!=actions){qCritical()<<"native accessible buttons missing or misnamed";app.exit(20);return;}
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
                if(row.value("kind").toString()!="text" && (r.size()!=4 || r[0].toInt()<boundary || r[1].toInt()<boundary)){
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
#include "main.moc"
