#include <QAbstractListModel>
#include <QElapsedTimer>
#include <QGuiApplication>
#include <QQuickView>
#include <QQuickItem>
#include <QQuickPaintedItem>
#include <QPainter>
#include <QList>
#include <QScreen>
#include <QTest>
#include <QQmlContext>
#include <QQmlComponent>
#include <QAccessible>
#include <QPointingDevice>
#include <QtMath>
#include <memory>
#include <functional>
#include <utility>
#include <QProcess>
#include <QWheelEvent>
#include <QTouchEvent>
#include <QMouseEvent>
#include <QSet>
#include <QEvent>
#include <QLineF>
#include <QMutex>
#include <QMutexLocker>
#include <QMetaProperty>
#include <QMetaEnum>
#include <limits>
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
    Q_PROPERTY(QString captureEpoch READ captureEpoch NOTIFY changed)
    Q_PROPERTY(bool strictAuthority READ strictAuthority NOTIFY changed)
    Q_PROPERTY(bool strictMode READ strictEpoch CONSTANT)
    Q_PROPERTY(QVariantMap strictPhysicalOrigin READ strictPhysicalOrigin NOTIFY changed)
    Q_PROPERTY(bool strictPhysicalDown READ strictPhysicalDown NOTIFY changed)
    Q_PROPERTY(bool strictRecoveryPending READ strictRecoveryPending NOTIFY changed)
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
        recoveryTimer.setInterval(10);
        QObject::connect(&recoveryTimer,&QTimer::timeout,this,[this]{
            if(!recovering){recoveryTimer.stop();return;}
            if(recoveryClock.elapsed()>2000){
                strictFailure("native recovery deadline expired without idle actual acknowledged frame");
                recoveryTimer.stop();return;
            }
            resumeStrictContext();
        });
        QObject::connect(&wakeTimer,&QTimer::timeout,this,[this]{
            if(!strictEpoch() && presentationAcknowledged() && !contactHeld && !scrollHeld && queuedAction.isEmpty()) {
                wakeInFlight=true;
                send({{"type","wake"},{"token",currentToken}});
            }
        });
    }
    bool strictEpoch() const{return strictTrial;}
    QString captureEpoch() const{return QString::number(strictCaptureSerial);}
    QString strictContextToken() const{return QString::number(strictContext);}
    quint64 nativeSceneSerial() const{return sceneSerial;}
    QByteArray strictRowsSnapshot()const{return QJsonDocument(QJsonArray::fromVariantList(currentRows)).toJson(QJsonDocument::Compact);}
    bool effectiveExposure() const {
        return strictWindow && strictWindow->isVisible() && strictWindow->isExposed() &&
               strictWindow->visibility()!=QWindow::Hidden && strictWindow->visibility()!=QWindow::Minimized;
    }
    void observeStrictWindow(QQuickView *window,std::function<QQuickItem*()> port) {
        strictWindow=window;strictPort=std::move(port);window->installEventFilter(this);
        syncStrictExposure();
    }
    void syncStrictExposure(){strictWindowVisibility(effectiveExposure());}
    bool strictPhysicalDown() const{return !mouseDevices.isEmpty()||!touchDevices.isEmpty();}
    int observedMouseDownCount()const{return mouseDevices.size();}
    bool strictRecoveryPending() const{return recovering;}
    quint64 observedPhysicalDenials()const{return physicalDenials;}
    quint64 observedRecoveryStarts()const{return recoveryStarts;}
    quint64 observedBeginRequests()const{return beginRequests;}
    QVariantMap strictPhysicalOrigin() const {
        if(!physicalEligible||!strictPhysicalDown()||physicalContext!=strictContext||
           physicalCapture!=strictCaptureSerial||physicalToken!=currentToken||!strictAuthority())return {};
        return {{"token",physicalToken},{"x",physicalPosition.x()},{"y",physicalPosition.y()}};
    }
    void clearPhysicalOrigin(){
        physicalEligible=false;physicalToken.clear();physicalId=-1;physicalDevice=nullptr;
    }
    void forgetPhysicalLifetime(){
        clearPhysicalOrigin();touchDevices.clear();mouseDevices.clear();physicalBlocked=false;
    }
    void recordPhysicalPress(const QPointingDevice *device,int id,const QPointF &windowPoint){
        clearPhysicalOrigin();
        const auto r=currentScroll.value("rect").toList();
        // QQuickWindow receives the original point in window coordinates;
        // our exact port is mapRectToScene() in that same scene coordinate
        // system. Check the viewport without converting to moving contentY.
        const QRectF viewport=r.size()==4?QRectF(r[0].toDouble(),r[1].toDouble(),r[2].toDouble(),r[3].toDouble()):QRectF{};
        if(!device||!strictAuthority()||!currentNativeGeometryMatches(false)||
           !qIsFinite(windowPoint.x())||!qIsFinite(windowPoint.y())||!viewport.contains(windowPoint)){
            qInfo()<<"strict physical contact not eligible for scroll origin"<<windowPoint;
            return;
        }
        physicalEligible=true;physicalDevice=device;physicalId=id;physicalPosition=windowPoint;
        physicalToken=currentToken;physicalContext=strictContext;physicalCapture=strictCaptureSerial;
        qInfo()<<"strict actual pre-dispatch scroll press captured"<<physicalToken<<physicalPosition
               <<"point_id"<<id<<"device_type"<<int(device->type());
    }
    void invalidatePhysicalMotion(const QString &why){
        if(!physicalBlocked){
            physicalBlocked=true;++physicalDenials;invalidateStrictCaptures();
            qInfo()<<"strict physical input denied"<<why;
        }
        clearPhysicalOrigin();
        // Any ambiguous additional contact during a native motion cannot
        // inherit the original motion or authorize a new scroll action.
        if(nativeMotionActive()||!strictOrigin.isEmpty())recoverUnadmittedMovement(why);
    }
    void observePhysicalEvent(QEvent *event){
        const bool wasDown=strictPhysicalDown(),wasEligible=physicalEligible,wasBlocked=physicalBlocked;
        const QString wasToken=physicalToken;
        switch(event->type()){
        case QEvent::TouchBegin:{
            auto *ev=static_cast<QTouchEvent*>(event);const auto *device=ev->pointingDevice();
            if(!device){recoverUnadmittedMovement("touch begin has no pointing device");return;}
            const bool alreadyDown=strictPhysicalDown();
            if(touchDevices.size()>=4&&!touchDevices.contains(device)){strictFailure("native touch device bound exceeded");return;}
            touchDevices.insert(device);
            const auto points=ev->points();
            if(alreadyDown||points.size()!=1||points.front().state()!=QEventPoint::State::Pressed||
               device->type()!=QInputDevice::DeviceType::TouchScreen){
                invalidatePhysicalMotion("ambiguous/indirect touch begin");break;
            }
            if(nativeMotionActive()||!strictOrigin.isEmpty()){
                recoverUnadmittedMovement("new physical contact during native motion");break;
            }
            // At the actual Pressed event QEventPoint::position is the
            // original window-local press, not a later moving handler point.
            recordPhysicalPress(device,points.front().id(),points.front().position());
            break;
        }
        case QEvent::TouchUpdate:{
            auto *ev=static_cast<QTouchEvent*>(event);const auto *device=ev->pointingDevice();
            if(!touchDevices.contains(device)||touchDevices.size()!=1||!mouseDevices.isEmpty()||
               ev->points().size()!=1||
               (physicalEligible&&(device!=physicalDevice||ev->points().front().id()!=physicalId)))
                invalidatePhysicalMotion("ambiguous/stale touch update");
            break;
        }
        case QEvent::TouchEnd:
        case QEvent::TouchCancel:{
            auto *ev=static_cast<QTouchEvent*>(event);const auto *device=ev->pointingDevice();
            if(touchDevices.contains(device)){
                if(event->type()==QEvent::TouchCancel){
                    invalidatePhysicalMotion("actual native touch cancellation");
                }else if(physicalEligible&&(device!=physicalDevice||ev->points().size()!=1||
                        ev->points().front().id()!=physicalId||ev->points().front().state()!=QEventPoint::State::Released)){
                    invalidatePhysicalMotion("touch end identity mismatch");
                }
                touchDevices.remove(device);clearPhysicalOrigin();
            }
            // An old release after a hidden-context retirement has no
            // current identity, and never changes the new epoch.
            break;
        }
        case QEvent::MouseButtonPress:
        case QEvent::MouseButtonDblClick:{
            auto *ev=static_cast<QMouseEvent*>(event);
            if(ev->source()!=Qt::MouseEventNotSynthesized||ev->button()!=Qt::LeftButton)break;
            const bool alreadyDown=strictPhysicalDown();
            const auto *device=ev->pointingDevice();
            if(!device){recoverUnadmittedMovement("mouse press has no pointing device");return;}
            if(device->type()!=QInputDevice::DeviceType::Mouse)break; // touch-to-mouse duplicate
            // Keep ALL observed physical device terminals, not just the
            // newest pointer. A second mouse must never replace the first
            // contact or unblock its held release.
            if(mouseDevices.size()>=4&&!mouseDevices.contains(device)){
                strictFailure("native mouse device bound exceeded");return;
            }
            mouseDevices.insert(device);
            if(alreadyDown||nativeMotionActive()||!strictOrigin.isEmpty()){
                invalidatePhysicalMotion("ambiguous/new mouse contact during native motion");break;
            }
            recordPhysicalPress(device,0,ev->position());break;
        }
        case QEvent::MouseMove:{
            auto *ev=static_cast<QMouseEvent*>(event);
            if(ev->source()!=Qt::MouseEventNotSynthesized||!ev->pointingDevice()||
               ev->pointingDevice()->type()!=QInputDevice::DeviceType::Mouse)break;
            if(!mouseDevices.isEmpty()&&(!mouseDevices.contains(ev->pointingDevice())||
               !(ev->buttons()&Qt::LeftButton)||mouseDevices.size()!=1||!touchDevices.isEmpty()))
                invalidatePhysicalMotion("mouse move identity mismatch");
            break;
        }
        case QEvent::MouseButtonRelease:{
            auto *ev=static_cast<QMouseEvent*>(event);
            if(ev->source()!=Qt::MouseEventNotSynthesized||ev->button()!=Qt::LeftButton||
               !ev->pointingDevice()||ev->pointingDevice()->type()!=QInputDevice::DeviceType::Mouse)break;
            if(mouseDevices.remove(ev->pointingDevice())){
                if(physicalDevice==ev->pointingDevice())clearPhysicalOrigin();
                if(!mouseDevices.isEmpty()){
                    // The other mouse still has an observed physical press.
                    // Invalidate authority; no release can transfer ownership.
                    invalidatePhysicalMotion("mouse terminal with another mouse still held");
                    if(!strictPhysicalDown()||strictAuthority()||!strictPhysicalOrigin().isEmpty())
                        strictFailure("ambiguous mouse release rearmed while another device was held");
                }
            }else if(!mouseDevices.isEmpty())invalidatePhysicalMotion("mouse release identity mismatch");
            break;
        }
        default:return;
        }
        // Do not let ambiguous contact clicks reuse a previously
        // captured native action. Rearm only after the actual terminal
        // event, with captures already invalidated.
        if(!strictPhysicalDown())physicalBlocked=false;
        // Do not schedule an extra scene turn for every pointer update.
        if(wasDown!=strictPhysicalDown()||wasEligible!=physicalEligible||
           wasBlocked!=physicalBlocked||wasToken!=physicalToken)emit changed();
    }
    bool eventFilter(QObject *watched,QEvent *event) override {
        if(strictTrial&&watched==strictWindow){
            if(event->type()==QEvent::Expose||event->type()==QEvent::Hide||
               event->type()==QEvent::Show||event->type()==QEvent::WindowStateChange){
                if(event->type()==QEvent::Hide||!effectiveExposure())strictWindowVisibility(false);
                QTimer::singleShot(0,this,[this]{syncStrictExposure();});
            }else observePhysicalEvent(event);
        }
        // Never accept, consume, or grab the actual original Qt event.
        return false;
    }
    bool currentNativeGeometryMatches(bool intermediate) const {
        if(!effectiveExposure()||!strictPort)return false;
        auto *port=strictPort();
        const auto r=currentScroll.value("rect").toList();
        if(!port||!port->isVisible()||r.size()!=4)return false;
        const auto v=port->mapRectToScene(QRectF(0,0,port->width(),port->height()));
        const double y=port->property("contentY").toDouble(),h=port->property("contentHeight").toDouble();
        return qIsFinite(y)&&y>=0&&qIsFinite(h)&&
            qAbs(v.x()-r[0].toDouble())<=0.1&&qAbs(v.y()-r[1].toDouble())<=0.1&&
            qAbs(v.width()-r[2].toDouble())<=0.1&&qAbs(v.height()-r[3].toDouble())<=0.1&&
            qAbs(h-currentScroll.value("content_height").toDouble())<=0.1&&
            (intermediate||(!port->property("moving").toBool()&&qAbs(y-currentScroll.value("offset").toDouble())<=0.1));
    }
    bool strictAuthority() const{
        return !strictTrial||(effectiveExposure()&&strictWindowVisible&&!recovering&&!physicalBlocked&&strictContextState=="ready"&&presentationAcknowledged()&&!nativeMotionActive()&&strictOrigin.isEmpty());
    }
    void invalidateStrictCaptures(){
        if(strictCaptureSerial==std::numeric_limits<quint64>::max()){strictFailure("native capture generation exhausted");return;}
        ++strictCaptureSerial;
    }
    void resumeStrictContext(){
        if(!strictWindowVisible||strictContextState!="suspended")return;
        if(recovering){
            if(recoveryResumed)return;
            if(strictPhysicalDown()||!currentNativeGeometryMatches(false))return;
            recoveryResumed=true;
            qInfo()<<"strict native recovery idle; one context resume";
        }
        if(strictContext==std::numeric_limits<quint64>::max()){strictFailure("native context exhausted");return;}
        ++strictContext;strictContextState="resuming";
        send({{"type","context_resume"}});
    }
    void recoverUnadmittedMovement(const QString &why){
        if(!strictTrial)return;
        if(recovering){
            if(recoveryResumed)strictFailure("native movement diverged during one recovery frame: "+why);
            return;
        }
        recovering=true;recoveryResumed=false;++recoveryStarts;clearPhysicalOrigin();
        recoveryClock.restart();recoveryTimer.start();
        qInfo()<<"strict native motion quarantined"<<why<<"physical_down"<<strictPhysicalDown();
        // One retirement only. The original toolkit contact stays down
        // until actual terminal event; no resume while dragging/flicking.
        suspendStrictContext();
    }
    void suspendStrictContext(){
        if(!strictTrial||strictContextState=="suspending"||strictContextState=="suspended")return;
        if(!strictProbeExpected.isEmpty()){strictFailure("lifecycle changed during independent negative wire probe");return;}
        strictRetiredContext=QString::number(strictContext);
        strictRetiredToken=currentToken;strictRetiredAckToken=sentToken;
        strictContextState="suspending";invalidateStrictCaptures();
        resetStrictMotion();
        strictContextState="suspending";actionInFlight=false;contactHeld=false;
        currentScroll["strict_restore"]=true;
        emit changed();
        send({{"type","context_suspend"}});
    }
    void strictWindowVisibility(bool visible){
        if(!strictTrial||strictWindowVisible==visible)return;
        strictWindowVisible=visible;
        if(!visible){
            // Hide retires the physical window lifetime. A later release
            // is stale even if the platform delivers it after re-show.
            forgetPhysicalLifetime();recovering=false;recoveryResumed=false;recoveryTimer.stop();
            suspendStrictContext();
        }else resumeStrictContext();
        emit changed();
    }
    // Qt blocks the GUI during synchronization. Only the identity actually
    // synchronized and subsequently swapped may acknowledge native paint.
    void synchronizedFrame(QQuickItem *port,bool glyphReady,const QString &glyphDetail,int stockGlyphs){
        if(!strictEpoch())return;
        QMutexLocker lock(&renderEpochLock);
        synchronizedToken=currentToken;synchronizedSerial=sceneSerial;
        synchronizedOffset=port?port->property("contentY").toDouble():-1.;
        synchronizedMoving=port&&port->property("moving").toBool();
        synchronizedContentHeight=port?port->property("contentHeight").toDouble():-1.;
        synchronizedGlyphReady=glyphReady;
        synchronizedViewport=port?port->mapRectToScene(QRectF(0,0,port->width(),port->height())):QRectF{};
        const QString diagnostic=synchronizedToken+QStringLiteral("|")+glyphDetail+QStringLiteral("|")+QString::number(stockGlyphs);
        if(!synchronizedToken.isEmpty()&&diagnostic!=strictLastSyncDiagnostic){
            strictLastSyncDiagnostic=diagnostic;
            qInfo()<<"strict synchronized actual frame candidate"<<synchronizedToken
                   <<"viewport"<<synchronizedViewport<<"offset"<<synchronizedOffset
                   <<"content_height"<<synchronizedContentHeight<<"moving"<<synchronizedMoving
                   <<"stock_painted_glyphs"<<stockGlyphs<<"ready"<<glyphReady<<glyphDetail;
        }
    }
    void swappedFrame(){
        QMutexLocker lock(&renderEpochLock);
        // Each synchronization tuple belongs to exactly one swap.
        // A swap without one cannot recycle the previous rendered receipt.
        if(synchronizedToken.isEmpty()){
            renderedToken.clear();
            if(!strictReportedMissingSwapTuple){strictReportedMissingSwapTuple=true;qInfo()<<"strict swap without synchronized presentation tuple";}
            return;
        }
        renderedToken=synchronizedToken;renderedSerial=synchronizedSerial;
        renderedOffset=synchronizedOffset;renderedMoving=synchronizedMoving;
        renderedContentHeight=synchronizedContentHeight;renderedGlyphReady=synchronizedGlyphReady;
        renderedViewport=synchronizedViewport;
        synchronizedToken.clear();
    }
    void strictFailure(const QString &why){
        qCritical()<<"strict native epoch protocol"<<why;
        QCoreApplication::exit(31);
    }
    void resetStrictMotion(){
        strictOrigin.clear();strictMotion.clear();strictOperation.clear();strictQueue={};
        strictSequence=0;strictSentFinal=false;strictExpectFinalScene=false;
        strictCancelRequested=false;strictCancelSent=false;strictFramePending=false;strictAwaitScene=false;
        strictTombstone.clear();strictInFlightSequence.clear();strictIntermediateScene=false;
        strictCompletingToken.clear();strictCancelAwaitScene=false;strictFinalAcknowledged=false;
        currentScroll.remove("strict_restore");
        scrollHeld=false;scrollSettlementPending=false;
        emit changed();
    }
    quint64 observedBeginRefusals()const{return strictBeginRefusals;}
    QPointF observedBeginPoint()const{return strictLastBeginPoint;}
    bool observedBeginMovement()const{return strictLastBeginMoved;}
    QInputDevice::DeviceType observedBeginDevice()const{return strictLastBeginDevice;}
    Q_INVOKABLE void strictScrollBegin(const QString &token,double x,double y,bool valid){
        if(!strictTrial)return;
        if(recovering){
            if(recoveryResumed)strictFailure("new native movement during recovery presentation");
            return;
        }
        const auto capture=strictPhysicalOrigin();
        const bool authorized=strictAuthority()&&valid&&!capture.isEmpty()&&token==currentToken&&
            token==capture.value("token").toString()&&qIsFinite(x)&&qIsFinite(y)&&
            qAbs(x-capture.value("x").toDouble())<=0.1&&qAbs(y-capture.value("y").toDouble())<=0.1;
        // Suspend activation synchronously with actual physical movement,
        // before asynchronous Rust Begin acceptance can arrive.
        invalidateStrictCaptures();scrollHeld=true;scrollSettlementPending=true;emit changed();
        if(!authorized){
            qInfo()<<"strict unadmitted native movement; retire and restore exact frame";
            recoverUnadmittedMovement("no matching pre-dispatch physical origin");return;
        }
        wakeTimer.stop();
        strictLastBeginPoint=QPointF(x,y);
        strictLastBeginDevice=physicalDevice?physicalDevice->type():QInputDevice::DeviceType::Unknown;
        auto *port=strictPort?strictPort():nullptr;
        strictLastBeginMoved=port&&(port->property("moving").toBool()||
            qAbs(port->property("contentY").toDouble()-currentScroll.value("offset").toDouble())>0.1);
        qInfo()<<"strict actual captured native press position"<<strictLastBeginPoint
               <<"physical native movement"<<strictLastBeginMoved<<"device_type"<<int(strictLastBeginDevice);
        strictOrigin=token;strictOperation="begin";strictSequence=0;++beginRequests;
        send({{"type","motion_begin"},{"token",token},{"origin","touch"},{"x",x},{"y",y}});
        emit changed();
    }
    void sendStrictCancel(){
        if(!strictMotion.isEmpty()&&!strictCancelSent&&strictOperation.isEmpty()&&!strictAwaitScene){
            strictCancelSent=true;strictTombstone=strictFramePending?currentToken:QString{};
            send({{"type","motion_cancel"},{"motion",strictMotion}});
        }
    }
    void strictLifecycleCancel(){
        if(strictTrial)suspendStrictContext();
    }
    Q_INVOKABLE void strictScrollCancel(const QString &origin){
        if(!strictEpoch()||origin!=strictOrigin||strictOrigin.isEmpty()||strictCancelRequested)return;
        strictCancelRequested=true;strictQueue={};scrollHeld=false;
        qInfo()<<"strict actual native lifecycle cancellation requested"<<origin;
        sendStrictCancel();
    }
    void queueStrictScroll(const QString &origin,double offset,bool final){
        if(!strictEpoch()||origin!=strictOrigin||strictOrigin.isEmpty()||strictCancelRequested||!qIsFinite(offset)||offset<0){
            qInfo()<<"strict native scroll sample rejected stale or unavailable";return;
        }
        if(strictSentFinal||strictQueue.value("final").toBool())return;
        if(!final&&!currentScroll.value("contour_motion").toBool())return;
        if(!strictQueue.isEmpty())++contourCoalesced;
        strictQueue={{"offset",offset},{"final",final}};
        if(final){scrollHeld=false;scrollSettlementPending=true;emit changed();}
        flushStrictMotion();
    }
    void flushStrictMotion(){
        if(strictCancelRequested){sendStrictCancel();return;}
        if(strictMotion.isEmpty()||strictQueue.isEmpty()||!strictOperation.isEmpty()||strictFramePending||!presentationAcknowledged())return;
        if(strictSequence==std::numeric_limits<quint64>::max()-1&&!strictQueue.value("final").toBool()){
            strictFailure("motion sequence exhausted");return;
        }
        if(strictSequence==std::numeric_limits<quint64>::max()){strictFailure("motion sequence exhausted");return;}
        strictSentFinal=strictQueue.value("final").toBool();
        const auto offset=strictQueue.value("offset");strictQueue={};
        strictOperation="queue";
        if(!strictSentFinal)++contourSamplesSent;
        strictInFlightSequence=QString::number(++strictSequence);
        send({{"type",strictSentFinal?"motion_end":"motion_sample"},{"motion",strictMotion},
              {"sequence",strictInFlightSequence},{"offset",offset}});
    }
    bool presentationAcknowledged() const {
        return ready() && (!strictTrial||(effectiveExposure()&&strictWindowVisible&&strictContextState=="ready"))
            && !wakeInFlight && !actionInFlight && acknowledgedSerial==sceneSerial;
    }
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
    Q_INVOKABLE void scrollMotionBegin(){if(strictEpoch())return;scrollHeld=true;wakeTimer.stop();}
    Q_INVOKABLE void scrollMotionEnd(){
        scrollHeld=false;
        if(!contactHeld && wakeAfter>=0 && presentationAcknowledged() && queuedAction.isEmpty() && swipeToken.isEmpty())
            wakeTimer.start(qMax(1,wakeAfter));
    }
    Q_INVOKABLE void beginSwipe(const QString &token,double node,double generation,double x,double y){
        if(strictEpoch()||!presentationAcknowledged()||token!=currentToken)return;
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
    void send(QJsonObject v) {
        if(strictTrial&&v.value("type")!="measure_text_result"&&v.value("type")!="quit"&&!v.contains("context"))
            v["context"]=QString::number(strictContext);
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
        if(strictEpoch()){queueStrictScroll(token,offset,final);return;}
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
        if(strictEpoch()){
            if(!effectiveExposure()){syncStrictExposure();return;}
            if(!strictAuthority()||token!=currentToken)return;
            if(!currentNativeGeometryMatches(false)){
                recoverUnadmittedMovement("native action geometry divergence");return;
            }
            if(token!=currentToken||!strictAuthority()||actionIdentity(node,generation).isEmpty()){
                qInfo()<<"strict captured native action rejected locally";return;
            }
            request["token"]=token;actionInFlight=true;send(request);return;
        }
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
    // Independent reference test harness only: deliberately deliver an old
    // or unavailable actual target to the Rust gate, not a synthetic click.
    bool probeEpochAction(QJsonObject request,const QString &expected){
        if(qgetenv("EXACT_WATCH_SCROLL_EPOCH_LAB")!="1"||!strictAuthority()||!strictProbeExpected.isEmpty())return false;
        request["type"]="press";if(!request.contains("context"))request["context"]=strictContextToken();
        strictProbeExpected=expected;strictProbeSerial=sceneSerial;
        strictProbeWireContext=request.value("context").toString();strictProbeWireToken=request.value("token").toString();
        strictProbeCurrentToken=currentToken;strictProbeRows=strictRowsSnapshot();
        actionInFlight=true;send(request);return true;
    }
    void finishEpochProbe(const QJsonObject &v){
        if(strictProbeExpected.isEmpty()||v.value("status").toString()!=strictProbeExpected||
           v.value("context").toString()!=strictProbeWireContext||v.value("token").toString()!=strictProbeWireToken){
            strictFailure("negative epoch probe receipt identity/status");return;
        }
        // Drain actual queued events twice; a denied action may not publish
        // a deferred state/scene change after its initial status.
        QTimer::singleShot(0,this,[this]{QTimer::singleShot(0,this,[this]{
            if(strictProbeSerial!=sceneSerial||strictProbeCurrentToken!=currentToken||strictProbeRows!=strictRowsSnapshot()){
                strictFailure("negative epoch probe unexpectedly changed state after event drainage");return;
            }
            qInfo()<<"actual strict negative wire receipt"<<strictProbeExpected<<"scene and rows unchanged after event drainage"<<currentToken;
            strictProbeExpected.clear();actionInFlight=false;emit epochProbeFinished();
        });});
    }
    Q_INVOKABLE void nativeViewEvent(const QString &token,double node,double generation,const QString &event,const QVariantList &args) {
        if(strictEpoch()||!presentationAcknowledged() || token!=currentToken) return;
        const auto identity=actionIdentity(node,generation);
        if(identity.value("kind")!="native-view") return;
        actionInFlight=true;
        send({{"type","view"},{"token",token},{"node",node},{"generation",generation},
              {"event",event},{"args",QJsonArray::fromVariantList(args)}});
    }
    void reportStrictAckHold(const QString &why) {
        const QString key=currentToken+QStringLiteral("|")+why;
        if(key==strictLastAckHold)return;
        strictLastAckHold=key;
        qInfo()<<"strict native ACK held"<<currentToken<<why;
    }
    void acknowledge(const QJsonArray &mounts={}) {
        if (!ready() || sceneSerial == sentSerial) return;
        if(strictEpoch()){
            if(!effectiveExposure()){
                reportStrictAckHold("native window not effectively exposed");syncStrictExposure();return;
            }
            QMutexLocker lock(&renderEpochLock);
            const QString consumedToken=renderedToken;
            renderedToken.clear();
            QString hold;
            if(!strictWindowVisible)hold="native exposure state not admitted";
            else if(strictContextState!="ready"&&strictContextState!="awaiting")hold="strict context is not awaiting/ready: "+strictContextState;
            else if(currentToken==strictTombstone)hold="superseded presentation token";
            else if(consumedToken!=currentToken||renderedSerial!=sceneSerial)hold="missing/mismatched actual synchronized swap tuple";
            else if(!renderedGlyphReady)hold="synchronized native glyph readiness not met";
            if(!hold.isEmpty()){reportStrictAckHold(hold);return;}
            const auto r=currentScroll.value("rect").toList();
            if(r.size()!=4||!qIsFinite(renderedOffset)||renderedOffset<0||
               qAbs(renderedViewport.x()-r[0].toDouble())>0.1||qAbs(renderedViewport.y()-r[1].toDouble())>0.1||
               qAbs(renderedViewport.width()-r[2].toDouble())>0.1||qAbs(renderedViewport.height()-r[3].toDouble())>0.1){
                strictFailure("rendered native viewport differs from actual shared geometry");return;
            }
            const double requested=currentScroll.value("offset").toDouble();
            if(!qIsFinite(renderedContentHeight)||qAbs(renderedContentHeight-currentScroll.value("content_height").toDouble())>0.1){
                strictFailure("rendered native content extent differs from actual shared scroll");return;
            }
            if(!currentNativeGeometryMatches(strictIntermediateScene)){
                lock.unlock();recoverUnadmittedMovement("pre-ACK native geometry divergence");return;
            }
            if(!strictIntermediateScene&&(renderedMoving||qAbs(renderedOffset-requested)>0.1)){
                qInfo()<<"strict native final frame not yet settled"<<renderedOffset<<requested;return;
            }
            qInfo()<<"strict actual rendered epoch"<<consumedToken<<"native offset"<<renderedOffset<<"shared offset"<<requested<<"moving"<<renderedMoving;
        }
        sentSerial = sceneSerial;sentToken=currentToken;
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
        if(strictTrial){strictWindowVisible=false;suspendStrictContext();}
        metricEpoch.clear();process.kill();QCoreApplication::exit(28);
    }
public:
    void receive() {
        while (process.canReadLine()) {
            const auto line=process.readLine();
            const auto doc=QJsonDocument::fromJson(line);
            const auto v=doc.object();
            const QString messageType=v.value("type").toString();
            if(strictTrial&&messageType!="measure_text"&&messageType!="error"){
                const auto wire=v.value("wire").toObject();
                const QString context=(messageType=="scene"?wire.value("context"):v.value("context")).toString();
                if(messageType=="epoch_rejected"&&!strictProbeExpected.isEmpty()&&
                   context==strictProbeWireContext&&v.value("token").toString()==strictProbeWireToken&&v.value("request")=="press"){
                    finishEpochProbe(v);continue;
                }
                const bool retired=context==strictRetiredContext&&!strictRetiredContext.isEmpty();
                if(retired&&messageType!="context_suspended"){
                    const QStringList known={"scene","acked","epoch_rejected","context_resumed","motion_began","motion_queued","motion_drained","motion_cancelled","result"};
                    if(!known.contains(messageType)){strictFailure("unknown retired context operation");return;}
                    // Exactly one retired context can still have ordered
                    // replies in flight. ACK rejection must name its known
                    // previously sent token, not an arbitrary epoch.
                    const QString retiredToken=v.value("token").toString();
                    if((messageType=="acked"||messageType=="epoch_rejected")&&
                       (retiredToken.isEmpty()||(retiredToken!=strictRetiredAckToken&&retiredToken!=strictRetiredToken))){
                        strictFailure("unknown retired ACK/receipt");return;
                    }
                    qInfo()<<"strict superseded context receipt discarded"<<context<<messageType;
                    continue;
                }
                if(context!=QString::number(strictContext)){strictFailure("unknown native context receipt");return;}
                if(messageType=="context_suspended"){
                    if(strictContextState!="suspending"||v.value("status")!="Applied"){strictFailure("unexpected context retirement");return;}
                    strictContextState="suspended";qInfo()<<"actual strict context retired"<<context;
                    resumeStrictContext();continue;
                }
                if(messageType=="context_resumed"){
                    if(strictContextState!="resuming"||v.value("status")!="Applied"){strictFailure("unexpected context resume");return;}
                    strictContextState="resume_receipt";continue;
                }
                if(strictContextState=="suspending"||strictContextState=="suspended"){
                    strictFailure("unretired receipt while hidden");return;
                }
                if(messageType=="scene"){
                    const QString cause=wire.value("cause").toString();
                    if(!v.value("scroll").toObject().value("strict_epoch").toBool()||v.value("token").toString().isEmpty()){
                        strictFailure("strict scene cannot fall back to legacy");return;
                    }
                    if(cause=="initial"&&strictContextState=="initial")strictContextState="awaiting";
                    else if(cause=="resume"&&strictContextState=="resume_receipt")strictContextState="awaiting";
                    else if(cause=="motion"&&strictAwaitScene&&wire.value("motion").toString()==strictMotion&&
                            wire.value("sequence").toString()==strictInFlightSequence&&wire.value("final").toBool()==strictSentFinal){
                        strictAwaitScene=false;strictIntermediateScene=!strictSentFinal;
                    }else if(cause=="cancel"&&strictCancelAwaitScene&&wire.value("motion").toString()==strictMotion){
                        strictAwaitScene=false;strictIntermediateScene=false;
                    }else if(cause=="action"&&strictContextState=="ready"&&actionInFlight&&strictProbeExpected.isEmpty()){
                        strictIntermediateScene=false;
                    }else {strictFailure("unmatched native scene cause/sequence");return;}
                }
            }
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
                if(strictTrial&&v.value("wire").toObject().value("cause")=="resume"){
                    currentScroll["strict_restore"]=true;strictIntermediateScene=false;
                }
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
                if(strictEpoch()&&strictExpectFinalScene){
                    strictCompletingToken=currentToken;strictExpectFinalScene=false;
                    if(strictCancelAwaitScene){
                        currentScroll["strict_restore"]=true;
                        strictCancelAwaitScene=false;
                    }
                }
                if(!profilePending.isEmpty()){
                    profilePending["scene_serial"]=double(sceneSerial);
                    profilePending["scene_token"]=currentToken;
                    profilePending["scene_receive_us"]=(profileClock.nsecsElapsed()-profileStartedNs)/1000.;
                }
                emit changed();
                if(strictTrial&&strictCancelRequested)sendStrictCancel();
            } else if(v.value("type")=="error") {
                qCritical() << v.value("message").toString(); QCoreApplication::exit(5);
            } else if(v.value("type")=="acked") {
                if(strictEpoch()){
                    const QString token=v.value("token").toString();
                    if(token==strictTombstone&&token!=currentToken){qInfo()<<"explicit superseded strict ACK"<<token;continue;}
                    if(!effectiveExposure()){syncStrictExposure();continue;}
                    if(!strictWindowVisible||token!=currentToken||token!=sentToken||sentSerial!=sceneSerial||
                        acknowledgedSerial==sceneSerial||v.value("status")!="Applied"){
                        strictFailure("unexpected native frame acknowledgement");return;
                    }
                    // The toolkit may move again between swap and Rust ACK.
                    // Do not rearm the admitted frame if it no longer matches.
                    if(!currentNativeGeometryMatches(strictIntermediateScene)){
                        recoverUnadmittedMovement("ACK receipt native geometry divergence");continue;
                    }
                    if(recovering){
                        if(!recoveryResumed||strictPhysicalDown()||!currentNativeGeometryMatches(false)){
                            strictFailure("recovery ACK did not prove idle native geometry");return;
                        }
                        recovering=false;recoveryResumed=false;recoveryTimer.stop();
                        qInfo()<<"strict actual fresh acknowledged recovery frame; native authority rearmed";
                    }
                    acknowledgedSerial=sceneSerial;
                    const bool restoredFrame=currentScroll.value("strict_restore").toBool();
                    strictContextState="ready";currentScroll.remove("strict_restore");
                    strictFramePending=false;
                    if(!strictCompletingToken.isEmpty()&&strictCompletingToken==currentToken){
                        if(strictCancelSent&&!strictFinalAcknowledged&&strictSentFinal&&!restoredFrame){
                            // The actual final ACK may win the race against
                            // a delayed cancellation. Wait for its refusal.
                            strictFinalAcknowledged=true;
                        }else resetStrictMotion();
                    }else flushStrictMotion();
                    emit changed();emit acknowledged(currentToken);
                    continue;
                }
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
            } else if(v.value("type")=="motion_began"){
                if(!strictEpoch()||strictOperation!="begin"){strictFailure("unexpected begin receipt");return;}
                if(v.value("token").toString()!=strictOrigin){strictFailure("unexpected native Begin identity");return;}
                if(v.value("status")=="RejectedStale"){
                    ++strictBeginRefusals;
                    qInfo()<<"strict native Begin refused; retire context before resuming"<<strictLastBeginPoint;
                    recoverUnadmittedMovement("Rust Begin refused actual captured origin");continue;
                }
                if(v.value("status")!="Applied"){strictFailure("unexpected Begin status");return;}
                strictMotion=v.value("motion").toString();strictOperation.clear();
                if(strictMotion.isEmpty()){strictFailure("missing native motion identity");return;}
                flushStrictMotion();
            } else if(v.value("type")=="motion_queued"){
                if(!strictEpoch()||strictOperation!="queue"||v.value("motion").toString()!=strictMotion||
                   v.value("sequence").toString()!=strictInFlightSequence){strictFailure("unexpected queue receipt");return;}
                strictOperation.clear();
                if(strictCancelRequested){sendStrictCancel();continue;}
                if(v.value("status")!="Applied"){strictFailure("native sample refused");return;}
                strictOperation="drain";
                send({{"type","motion_drain"},{"motion",strictMotion},{"sequence",strictInFlightSequence}});
            } else if(v.value("type")=="motion_drained"){
                if(!strictEpoch()||strictOperation!="drain"||v.value("motion").toString()!=strictMotion||
                   v.value("sequence").toString()!=strictInFlightSequence){strictFailure("unexpected drain receipt");return;}
                strictOperation.clear();
                if(v.value("frame").toBool()&&v.value("status")=="Applied"){
                    strictFramePending=true;strictAwaitScene=true;strictExpectFinalScene=strictSentFinal;
                }else if(v.value("status")=="NoChange"&&!strictSentFinal){flushStrictMotion();}
                else {strictFailure("native drain refused or final frame missing");return;}
            } else if(v.value("type")=="motion_cancelled"){
                if(!strictEpoch()||!strictCancelSent||v.value("motion").toString()!=strictMotion){strictFailure("unexpected native cancel");return;}
                if(v.value("status")=="RejectedStale"&&strictFinalAcknowledged){
                    resetStrictMotion();emit strictMotionReady();continue;
                }
                if(v.value("status")!="Applied"){strictFailure("native cancel refused");return;}
                qInfo()<<"strict actual native cancellation acknowledged"<<strictMotion;
                strictOperation.clear();strictFramePending=true;strictAwaitScene=true;
                strictExpectFinalScene=true;strictCancelAwaitScene=true;
            } else if(v.value("type")=="epoch_rejected"){
                if(v.value("request")=="ack"&&v.value("token").toString()==strictTombstone&&!strictTombstone.isEmpty()){
                    qInfo()<<"explicit superseded ACK refused"<<strictTombstone;
                }else{strictFailure("unexpected epoch rejection");return;}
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
                if(strictEpoch()){
                    if(!strictProbeExpected.isEmpty()){
                        finishEpochProbe(v);
                    }else if(status!="Applied")actionInFlight=false;
                }else if (status!="Applied") QCoreApplication::exit(13);
            }
        }
    }
signals:
    void changed();
    void acknowledged(const QString &token);
    void epochProbeFinished();
    void strictMotionReady();
private:
    const bool strictTrial=qgetenv("EXACT_WATCH_SCROLL_EPOCH_TRIAL")=="1";
    QTimer recoveryTimer;
    QElapsedTimer recoveryClock;
    bool recovering=false,recoveryResumed=false,physicalEligible=false,physicalBlocked=false;
    quint64 physicalDenials=0,recoveryStarts=0,beginRequests=0;
    QSet<const QPointingDevice*> touchDevices,mouseDevices;
    const QPointingDevice *physicalDevice=nullptr;
    int physicalId=-1;
    QPointF physicalPosition;
    QString physicalToken;
    quint64 physicalContext=0,physicalCapture=0;
    QQuickView *strictWindow=nullptr;
    std::function<QQuickItem*()> strictPort;
    bool strictWindowVisible=false;
    quint64 strictBeginRefusals=0;
    QPointF strictLastBeginPoint;
    bool strictLastBeginMoved=false;
    QInputDevice::DeviceType strictLastBeginDevice=QInputDevice::DeviceType::Unknown;
    quint64 strictContext=1,strictCaptureSerial=1;
    QString strictContextState="initial",strictRetiredContext,strictRetiredToken,strictRetiredAckToken,sentToken;
    QString strictTombstone,strictInFlightSequence;
    bool strictAwaitScene=false,strictIntermediateScene=false;
    QString currentToken, currentTitle, metricEpoch;
    QMutex renderEpochLock;
    QString synchronizedToken,renderedToken,strictLastSyncDiagnostic,strictLastAckHold;
    bool strictReportedMissingSwapTuple=false;
    quint64 synchronizedSerial=0,renderedSerial=0;
    double synchronizedOffset=-1.,renderedOffset=-1.;
    bool synchronizedMoving=false,renderedMoving=false;
    double synchronizedContentHeight=-1.,renderedContentHeight=-1.;
    bool synchronizedGlyphReady=false,renderedGlyphReady=false;
    QRectF synchronizedViewport,renderedViewport;
    QString strictOrigin,strictMotion,strictOperation,strictCompletingToken,strictProbeExpected;
    quint64 strictProbeSerial=0;
    QString strictProbeWireContext,strictProbeWireToken,strictProbeCurrentToken;
    QByteArray strictProbeRows;
    QJsonObject strictQueue;
    quint64 strictSequence=0;
    bool strictSentFinal=false,strictExpectFinalScene=false,strictFramePending=false;
    bool strictCancelRequested=false,strictCancelSent=false,strictCancelAwaitScene=false,strictFinalAcknowledged=false;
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
// Strict reference fixture: distinguish genuine qml-asteroid Icon
// (a native QQuickPaintedItem) from a Qt Image canonical vector. The stock
// Icon class has only name/color properties, not Image.source/status.
// A bounded readout of its own native paint callback proves its cached
// raster is nonempty. It is NOT a substitute view, screenshot, or frame ACK.
static bool exactMetaClass(QObject *item,const char *name){
    for(auto *m=item?item->metaObject():nullptr;m;m=m->superClass())
        if(QByteArray(m->className())==name)return true;
    return false;
}
static void collectStockIcons(QQuickItem *item,const QString &asset,QList<QQuickPaintedItem*> &found){
    if(!item||!item->isVisible())return;
    if(exactMetaClass(item,"Icon")&&item->property("name").toString()==asset){
        if(auto *painted=qobject_cast<QQuickPaintedItem*>(item))found.append(painted);
    }
    for(auto *child:item->childItems())collectStockIcons(child,asset,found);
}
static bool stockIconRasterReady(QQuickItem *owner,const QString &asset,QString &why){
    QList<QQuickPaintedItem*> matches;
    collectStockIcons(owner,asset,matches);
    if(matches.size()!=1){why=QStringLiteral("expected exactly one actual stock Icon: ")+asset;return false;}
    auto *native=matches.front();
    const double w=native->width(),h=native->height();
    if(!qIsFinite(w)||!qIsFinite(h)||w<=0||h<=0||w>256||h>256){
        why=QStringLiteral("stock Icon invalid bounded raster geometry: ")+asset;return false;
    }
    QImage raster(QSize(qCeil(w),qCeil(h)),QImage::Format_ARGB32_Premultiplied);
    if(raster.isNull()){why=QStringLiteral("stock Icon raster allocation refused: ")+asset;return false;}
    raster.fill(Qt::transparent);
    {
        QPainter painter(&raster);
        if(!painter.isActive()){why=QStringLiteral("stock Icon painter unavailable: ")+asset;return false;}
        // This is the pinned toolkit's public virtual paint(), reading
        // the same actual cached pixmap as its scene graph paint.
        native->paint(&painter);
    }
    for(int y=0;y<raster.height();++y){
        const auto *pixels=reinterpret_cast<const QRgb*>(raster.constScanLine(y));
        for(int x=0;x<raster.width();++x)if(qAlpha(pixels[x])!=0)return true;
    }
    why=QStringLiteral("stock Icon actual cached paint empty: ")+asset;
    return false;
}
static bool canonicalImageReady(QQuickItem *item,const QString &asset,QString &why){
    if(!item||!exactMetaClass(item,"QQuickImage")||
       item->property("canonicalAssetName").toString()!=asset||
       item->property("source").toString().isEmpty()||
       !item->property("nativeGlyphReady").toBool()){
        why=QStringLiteral("canonical Qt Image source/ready identity refusal: ")+asset;return false;
    }
    const int index=item->metaObject()->indexOfProperty("status");
    if(index<0){why=QStringLiteral("canonical Qt Image has no actual status: ")+asset;return false;}
    const auto property=item->metaObject()->property(index);
    const char *state=property.isEnumType()?property.enumerator().valueToKey(item->property("status").toInt()):nullptr;
    if(!state||QByteArray(state)!="Ready"){
        why=QStringLiteral("canonical Qt Image status not Ready: ")+asset;return false;
    }
    return true;
}
static bool strictSynchronizedGlyphsReady(QQuickItem *root,const QVariantList &rows,QString &why,int &stockGlyphs){
    int admittedGlyphs=0;
    auto ready=[&](QQuickItem *item,const QVariantMap &icon){
        if(++admittedGlyphs>256){why=QStringLiteral("native glyph diagnostic bound exceeded");return false;}
        const QString asset=icon.value("asset").toString();
        if(asset.isEmpty()){why=QStringLiteral("native glyph asset missing");return false;}
        if(!icon.value("svg").toString().isEmpty())return canonicalImageReady(item,asset,why);
        if(!stockIconRasterReady(item,asset,why))return false;
        ++stockGlyphs;return true;
    };
    for(const auto &entry:rows){
        const auto row=entry.toMap();
        if(row.value("kind")=="icon"){
            auto *item=findVisualItem(root,QStringLiteral("native-passive-icon-")+row.value("node").toString());
            if(!ready(item,row))return false;
        }
        for(const auto &entry:row.value("icons").toList()){
            const auto icon=entry.toMap();
            const QString name=icon.value("slot")=="atomic"?
                QStringLiteral("native-action-")+row.value("node").toString():
                QStringLiteral("native-icon-")+icon.value("node").toString();
            if(!ready(findVisualItem(root,name),icon))return false;
        }
    }
    why=QStringLiteral("all admitted native glyph identities and readiness verified");
    return true;
}
// Independently exercise the actual toolkit paint callback with a real
// native stock glyph, a genuinely missing name and a real empty raster.
// These detached controls never enter the presentation or app action model.
static bool strictStockGlyphControls(QQmlEngine *engine){
    struct Control {QString asset,color;bool expected;};
    const QList<Control> cases={
        {QStringLiteral("ios-pin"),QStringLiteral("white"),true},
        {QStringLiteral("ios-exact-missing-stock-glyph-probe"),QStringLiteral("white"),false},
        {QStringLiteral("ios-pin"),QStringLiteral("transparent"),false}
    };
    for(const auto &c:cases){
        QQmlComponent component(engine);
        const QString qml=QStringLiteral(R"QML(import QtQuick
import org.asteroid.controls
Icon { width: 16; height: 16; name: "%1"; color: "%2" })QML").arg(c.asset,c.color);
        component.setData(qml.toUtf8(),QUrl());
        std::unique_ptr<QObject> object(component.create());
        auto *item=qobject_cast<QQuickItem*>(object.get());
        QString why;
        const bool result=stockIconRasterReady(item,c.asset,why);
        if(!item||result!=c.expected||(!c.expected&&!why.startsWith("stock Icon actual cached paint empty:"))){
            qCritical()<<"actual stock Icon readiness independent control failed"<<c.asset<<c.color<<result<<why<<component.errors();return false;
        }
        qInfo()<<"actual stock Icon readiness independent control"<<c.asset<<c.color<<"ready"<<result<<why;
    }
    return true;
}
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
        // Fixed-profile desktop proof has no real dynamic stock metric
        // rebind yet. Physical viewport changes retire this provider/process.
        if(qgetenv("EXACT_WATCH_SCROLL_EPOCH_TRIAL")=="1"){
            QObject::connect(&view,&QQuickView::widthChanged,&bridge,[&bridge]{bridge.invalidateMetrics();});
            QObject::connect(&view,&QQuickView::heightChanged,&bridge,[&bridge]{bridge.invalidateMetrics();});
            if(qgetenv("EXACT_WATCH_SCROLL_EPOCH_LAB")=="1"&&!strictStockGlyphControls(view.engine()))return 31;
            bridge.observeStrictWindow(&view,[&view]{return findVisualItem(view.rootObject(),QStringLiteral("native-scroll-port"));});
            QObject::connect(&view,&QQuickView::visibilityChanged,&bridge,[&bridge](QWindow::Visibility){
                bridge.syncStrictExposure();
            });
        }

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
    if(!original&&qgetenv("EXACT_WATCH_SCROLL_EPOCH_TRIAL")=="1"){
        QObject::connect(&view,&QQuickView::beforeSynchronizing,&bridge,[&]{
            QString glyphDetail;int stockGlyphs=0;
            const bool glyphReady=strictSynchronizedGlyphsReady(view.rootObject(),bridge.rows(),glyphDetail,stockGlyphs);
            bridge.synchronizedFrame(findVisualItem(view.rootObject(),QStringLiteral("native-scroll-port")),
                                     glyphReady,glyphDetail,stockGlyphs);
        },Qt::DirectConnection);
        QObject::connect(&view,&QQuickView::frameSwapped,&bridge,[&]{bridge.swappedFrame();},Qt::DirectConnection);
    }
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
    double strictOnceStartOffset=-1.;
    QPoint strictOnceExpectedPoint;
    quint64 strictOnceBeginBefore=0,strictOnceRecoveryBefore=0;
    QInputDevice::DeviceType strictOnceExpectedDevice=QInputDevice::DeviceType::Unknown;
    QJsonObject rememberedEpochAction;
    QString lifecycleOldToken,lifecycleOldContext;
    QByteArray lifecycleOldRows;
    bool heldReleasePending=false,lifecycleRowsMustMatch=false;
    QPoint heldReleasePoint;
    QString heldCaptureOwner;
    bool shapeBeginCheck=false;
    bool physicalMultiCheck=false;
    QString physicalMultiKind;
    quint64 physicalMultiDenials=0,physicalMultiRecovery=0,physicalMultiBegins=0,physicalMultiSerial=0;
    QString physicalMultiToken,physicalMultiContext;
    QByteArray physicalMultiRows;
    double physicalMultiOffset=0.;
    quint64 shapeBeginBefore=0;
    QPointF shapeBeginExpected;

    std::function<void()> driveExact;
    driveExact=[&]{
        if(waiting || captureScheduled || nativeDragInProgress || bridge.nativeMotionActive() || !bridge.presentationAcknowledged()) return;
        if(physicalMultiCheck){
            physicalMultiCheck=false;
            const auto recoveries=bridge.observedRecoveryStarts()-physicalMultiRecovery;
            const bool sameIdentity=bridge.token()==physicalMultiToken&&bridge.strictContextToken()==physicalMultiContext&&bridge.nativeSceneSerial()==physicalMultiSerial;
            bool oldOk=false,newOk=false;
            const auto oldContext=physicalMultiContext.toULongLong(&oldOk),newContext=bridge.strictContextToken().toULongLong(&newOk);
            const bool oneFresh=oldOk&&newOk&&oldContext<std::numeric_limits<quint64>::max()&&
                newContext==oldContext+1&&bridge.token()!=physicalMultiToken&&bridge.nativeSceneSerial()>physicalMultiSerial;
            if(!bridge.strictAuthority()||bridge.strictPhysicalDown()||
               bridge.observedPhysicalDenials()<=physicalMultiDenials||bridge.observedBeginRequests()!=physicalMultiBegins||
               recoveries>1||(recoveries==0&&!sameIdentity)||(recoveries==1&&!oneFresh)||
               bridge.strictRowsSnapshot()!=physicalMultiRows||
               qAbs(bridge.scrollPort().value("offset").toDouble()-physicalMultiOffset)>0.1){
                qCritical()<<"actual ambiguous multitouch mutated state or admitted motion"<<recoveries;app.exit(31);return;
            }
            const QJsonObject result{{"action",physicalMultiKind},{"denials_delta",double(bridge.observedPhysicalDenials()-physicalMultiDenials)},
                {"begin_delta",double(bridge.observedBeginRequests()-physicalMultiBegins)},{"recoveries",double(recoveries)},
                {"same_state",bridge.strictRowsSnapshot()==physicalMultiRows&&qAbs(bridge.scrollPort().value("offset").toDouble()-physicalMultiOffset)<=0.1},
                {"same_presentation",sameIdentity},{"fresh_ack",oneFresh},{"physical_down",bridge.strictPhysicalDown()},
                {"offset_before",physicalMultiOffset},{"offset_after",bridge.scrollPort().value("offset").toDouble()}};
            qInfo().noquote()<<"actual ambiguous physical input receipt"<<QJsonDocument(result).toJson(QJsonDocument::Compact);
        }
        if(!lifecycleOldToken.isEmpty()){
            if(bridge.token()==lifecycleOldToken||bridge.strictContextToken()==lifecycleOldContext||
               (lifecycleRowsMustMatch&&bridge.strictRowsSnapshot()!=lifecycleOldRows)){
                qCritical()<<"native lifecycle failed fresh context or changed state";app.exit(31);return;
            }
            if(shapeBeginCheck){
                shapeBeginCheck=false;
                if(bridge.observedBeginRefusals()!=shapeBeginBefore+1||!bridge.observedBeginMovement()||
                   QLineF(bridge.observedBeginPoint(),shapeBeginExpected).length()>0.1){
                    qCritical()<<"actual out-of-shape press was not captured/refused"<<bridge.observedBeginPoint()<<shapeBeginExpected;
                    app.exit(31);return;
                }
                qInfo()<<"actual captured out-of-shape native motion denied"<<shapeBeginExpected;
            }
            qInfo()<<"actual native lifecycle fresh acknowledged context"<<lifecycleOldContext<<bridge.strictContextToken();
            lifecycleOldToken.clear();lifecycleOldContext.clear();
            if(heldReleasePending){
                heldReleasePending=false;waiting=true;
                const auto token=bridge.token();const auto serial=bridge.nativeSceneSerial();const auto rows=bridge.strictRowsSnapshot();
                auto *owner=findVisualItem(view.rootObject(),heldCaptureOwner);
                if(owner&&owner->property("hasCapturedPress").toBool()){qCritical()<<"old native press capture survived lifecycle";app.exit(31);return;}
                QTest::mouseRelease(&view,Qt::LeftButton,Qt::NoModifier,heldReleasePoint,20);
                QTimer::singleShot(0,&app,[&,token,serial,rows]{QTimer::singleShot(0,&app,[&,token,serial,rows]{
                    if(token!=bridge.token()||serial!=bridge.nativeSceneSerial()||rows!=bridge.strictRowsSnapshot()){
                        qCritical()<<"held old native press retargeted after hide/re-show";app.exit(31);return;
                    }
                    qInfo()<<"actual held press release after fresh context did not mutate state";
                    waiting=false;driveExact();
                });});return;
            }
        }
        if(strictOnceStartOffset>=0.){
            const double now=bridge.scrollPort().value("offset").toDouble();
            if(now<=strictOnceStartOffset+1.||bridge.observedBeginRequests()!=strictOnceBeginBefore+1||
               bridge.observedRecoveryStarts()!=strictOnceRecoveryBefore||!bridge.observedBeginMovement()||
               bridge.observedBeginDevice()!=strictOnceExpectedDevice||
               QLineF(bridge.observedBeginPoint(),strictOnceExpectedPoint).length()>0.1){
                qCritical()<<"actual native single gesture did not prove original contact and scroll"<<now<<strictOnceStartOffset
                           <<bridge.observedBeginPoint()<<strictOnceExpectedPoint
                           <<int(bridge.observedBeginDevice())<<int(strictOnceExpectedDevice);app.exit(31);return;
            }
            qInfo()<<"actual native single gesture settled"<<strictOnceStartOffset<<now
                   <<"pre-dispatch physical contact verified"<<strictOnceExpectedPoint;
            strictOnceStartOffset=-1.;
        }
        if(nextAction<actions.size()){
            auto label=actions[nextAction];
            if(label.startsWith("epoch:")){
                if(!bridge.strictEpoch()||qgetenv("EXACT_WATCH_SCROLL_EPOCH_LAB")!="1"){app.exit(31);return;}
                const auto port=bridge.scrollPort().value("rect").toList();
                if(port.size()!=4){app.exit(31);return;}
                const QRectF clip(port[0].toDouble(),port[1].toDouble(),port[2].toDouble(),port[3].toDouble());
                if(label=="epoch:multi-touch-no-origin"||label=="epoch:multi-mouse-no-transfer"){
                    ++nextAction;waiting=true;nativeDragInProgress=true;
                    physicalMultiCheck=true;physicalMultiKind=label;physicalMultiDenials=bridge.observedPhysicalDenials();
                    physicalMultiRecovery=bridge.observedRecoveryStarts();physicalMultiBegins=bridge.observedBeginRequests();
                    physicalMultiToken=bridge.token();physicalMultiContext=bridge.strictContextToken();
                    physicalMultiSerial=bridge.nativeSceneSerial();physicalMultiRows=bridge.strictRowsSnapshot();
                    physicalMultiOffset=bridge.scrollPort().value("offset").toDouble();
                    if(label=="epoch:multi-mouse-no-transfer"){
                        // Two explicit public Qt mouse devices exercise
                        // the actual window observer/terminal authority.
                        // This is a synthetic adapter negative, not a
                        // physical two-mouse hardware qualification.
                        static auto *first=new QPointingDevice("Exact lab mouse A",0x575701,QInputDevice::DeviceType::Mouse,
                            QPointingDevice::PointerType::Generic,QInputDevice::Capability::Position,1,3,QString{},QPointingDeviceUniqueId{},&app);
                        static auto *second=new QPointingDevice("Exact lab mouse B",0x575702,QInputDevice::DeviceType::Mouse,
                            QPointingDevice::PointerType::Generic,QInputDevice::Capability::Position,1,3,QString{},QPointingDeviceUniqueId{},&app);
                        const QPointF pt=clip.center();
                        auto sendMouse=[&](QEvent::Type type,const QPointingDevice *device,Qt::MouseButtons buttons){
                            QMouseEvent event(type,pt,pt,view.mapToGlobal(pt.toPoint()),Qt::LeftButton,buttons,
                                              Qt::NoModifier,Qt::MouseEventNotSynthesized,device);
                            QCoreApplication::sendEvent(&view,&event);
                        };
                        sendMouse(QEvent::MouseButtonPress,first,Qt::LeftButton);
                        if(bridge.observedMouseDownCount()!=1||!bridge.strictPhysicalDown()||bridge.strictPhysicalOrigin().isEmpty()){
                            qCritical()<<"first explicit mouse did not capture native owner";app.exit(31);return;
                        }
                        sendMouse(QEvent::MouseButtonPress,second,Qt::LeftButton);
                        if(bridge.observedMouseDownCount()!=2||bridge.strictAuthority()||!bridge.strictPhysicalOrigin().isEmpty()){
                            qCritical()<<"second explicit mouse transferred native authority";app.exit(31);return;
                        }
                        sendMouse(QEvent::MouseButtonRelease,second,Qt::NoButton);
                        if(bridge.observedMouseDownCount()!=1||!bridge.strictPhysicalDown()||bridge.strictAuthority()||
                           !bridge.strictPhysicalOrigin().isEmpty()){
                            qCritical()<<"second explicit mouse terminal unblocked first held lifetime";app.exit(31);return;
                        }
                        qInfo()<<"actual two-device synthetic mouse terminal retained first held lifetime";
                        sendMouse(QEvent::MouseButtonRelease,first,Qt::NoButton);
                        if(bridge.observedMouseDownCount()!=0||bridge.strictPhysicalDown()){
                            qCritical()<<"all explicit mouse terminals did not drain";app.exit(31);return;
                        }
                        nativeDragInProgress=false;
                        QTimer::singleShot(0,&app,[&]{QTimer::singleShot(0,&app,[&]{waiting=false;driveExact();});});return;
                    }
                    const QPoint a(qRound(clip.center().x()-20),qRound(clip.top()+clip.height()*0.75)),
                                 b(qRound(clip.center().x()+20),a.y());
                    const QPoint delta(0,-qRound(clip.height()*0.35));
                    static auto *multiDevice=QTest::createTouchDevice(QInputDevice::DeviceType::TouchScreen);
                    auto sequence=QTest::touchEvent(&view,multiDevice,false);
                    sequence.press(0,a,&view).press(1,b,&view).commit();
                    for(int i=1;i<=8;++i){
                        QTest::qWait(20);sequence.move(0,a+delta*i/8,&view).move(1,b+delta*i/8,&view).commit();
                    }
                    sequence.release(0,a+delta,&view).release(1,b+delta,&view).commit();
                    nativeDragInProgress=false;
                    // Drain actual event loop before checking the exact
                    // shared action/geometry state, no fake direct wire press.
                    QTimer::singleShot(0,&app,[&]{QTimer::singleShot(0,&app,[&]{waiting=false;driveExact();});});return;
                }
                if(label=="epoch:hide-native"||label=="epoch:minimize-native"||label.startsWith("epoch:held-hide:")){
                    ++nextAction;waiting=true;
                    lifecycleOldToken=bridge.token();lifecycleOldContext=bridge.strictContextToken();
                    lifecycleOldRows=bridge.strictRowsSnapshot();lifecycleRowsMustMatch=true;
                    if(label.startsWith("epoch:held-hide:")){
                        for(const auto &entry:bridge.rows()){
                            const auto row=entry.toMap();
                            if(row.value("label")!=label.mid(16))continue;
                            auto *native=findVisualItem(view.rootObject(),QStringLiteral("native-action-")+row.value("node").toString());
                            if(!native||!native->isEnabled())continue;
                            const auto bounds=native->mapRectToScene(QRectF(0,0,native->width(),native->height()));
                            if(!clip.contains(bounds))continue;
                            heldReleasePoint=bounds.center().toPoint();heldReleasePending=true;
                            heldCaptureOwner=QStringLiteral("native-capture-owner-")+row.value("node").toString();break;
                        }
                        if(!heldReleasePending){app.exit(31);return;}
                        QTest::mousePress(&view,Qt::LeftButton,Qt::NoModifier,heldReleasePoint,20);
                        auto *owner=findVisualItem(view.rootObject(),heldCaptureOwner);
                        if(!owner||!owner->property("hasCapturedPress").toBool()||
                           owner->property("capturedPresentationToken").toString()!=lifecycleOldToken){
                            qCritical()<<"native held contact did not capture actual presentation";app.exit(31);return;
                        }
                    }
                    const bool minimized=label=="epoch:minimize-native";
                    if(minimized)view.showMinimized();else view.hide();
                    QTimer::singleShot(150,&app,[&,minimized]{
                        if(bridge.effectiveExposure()||bridge.strictAuthority()){
                            qCritical()<<"actual native hide/minimize did not revoke exposure";app.exit(31);return;
                        }
                        if(minimized)view.showNormal();else view.show();
                        waiting=false;view.update();driveExact();
                    });return;
                }
                if(label=="epoch:wheel-without-origin"||label=="epoch:shape-refused-begin"){
                    ++nextAction;waiting=true;
                    lifecycleOldToken=bridge.token();lifecycleOldContext=bridge.strictContextToken();
                    lifecycleOldRows=bridge.strictRowsSnapshot();lifecycleRowsMustMatch=true;
                    if(label=="epoch:wheel-without-origin"){
                        const QPointF pt=clip.center();
                        QWheelEvent wheel(pt,view.mapToGlobal(pt.toPoint()),QPoint(0,-120),QPoint(0,-120),
                            Qt::NoButton,Qt::NoModifier,Qt::ScrollUpdate,false);
                        QCoreApplication::sendEvent(&view,&wheel);
                    }else{
                        // Lower corner at the wide round viewport is outside its
                        // inscribed silhouette. Upward drag can increase offset
                        // even from top; the old downward-at-zero case could not.
                        if(!expectedRound){app.exit(31);return;}
                        const QPoint a(qRound(clip.left()+2),qRound(clip.bottom()-2)),b(a.x(),qRound(clip.top()+clip.height()*0.45));
                        const QPointF center(view.width()/2.,(view.height()+expectedFlat)/2.);
                        const double radius=qMin(double(view.width()),double(view.height()+expectedFlat))/2.;
                        if(!clip.contains(a)||QLineF(a,center).length()<=radius){qCritical()<<"fixture point is not outside round silhouette";app.exit(31);return;}
                        shapeBeginCheck=true;shapeBeginBefore=bridge.observedBeginRefusals();shapeBeginExpected=a;
                        qInfo()<<"actual requested out-of-shape press"<<a<<"radius"<<radius<<"center"<<center<<"upward displacement"<<(a.y()-b.y());
                        QTest::mousePress(&view,Qt::LeftButton,Qt::NoModifier,a,10);
                        for(int i=1;i<=8;++i){QTest::qWait(20);QTest::mouseMove(&view,a+(b-a)*i/8,20);}
                        QTest::mouseRelease(&view,Qt::LeftButton,Qt::NoModifier,b,20);
                    }
                    QTimer::singleShot(150,&app,[&]{waiting=false;driveExact();});return;
                }
                if(label=="epoch:cancel-native"||label=="epoch:interrupt-native"){
                    // Real native mouse drag followed by actual window
                    // lifecycle hide. Do not synthesize a cancellation ACK.
                    ++nextAction;waiting=true;nativeDragInProgress=true;
                    const QPoint a(qRound(clip.center().x()),qRound(clip.top()+clip.height()*0.8));
                    const QPoint b(a.x(),qRound(clip.top()+clip.height()*0.25));
                    QTest::mousePress(&view,Qt::LeftButton,Qt::NoModifier,a,10);
                    for(int i=1;i<=8;++i){QTest::qWait(20);QTest::mouseMove(&view,a+(b-a)*i/8,20);}
                    if(!bridge.nativeMotionActive()){qCritical()<<"actual cancellation fixture never entered native motion";app.exit(31);return;}
                    if(label=="epoch:interrupt-native"){
                        auto *nativePort=findVisualItem(view.rootObject(),QStringLiteral("native-scroll-port"));
                        if(!nativePort||!QMetaObject::invokeMethod(nativePort,"interruptStrictMotion")){app.exit(31);return;}
                    }else{
                        lifecycleOldToken=bridge.token();lifecycleOldContext=bridge.strictContextToken();lifecycleRowsMustMatch=false;
                        view.hide();
                    }
                    QTest::mouseRelease(&view,Qt::LeftButton,Qt::NoModifier,b,20);
                    nativeDragInProgress=false;
                    const bool hidden=label=="epoch:cancel-native";
                    QTimer::singleShot(150,&app,[&,hidden]{if(hidden)view.show();waiting=false;view.update();driveExact();});
                    return;
                }
                if(label=="epoch:resize-reject"||label.startsWith("epoch:held-resize:")){
                    if(label.startsWith("epoch:held-resize:")){
                        bool pressed=false;
                        for(const auto &entry:bridge.rows()){
                            const auto row=entry.toMap();
                            if(row.value("label")!=label.mid(18))continue;
                            auto *native=findVisualItem(view.rootObject(),QStringLiteral("native-action-")+row.value("node").toString());
                            if(!native||!native->isEnabled())continue;
                            const auto bounds=native->mapRectToScene(QRectF(0,0,native->width(),native->height()));
                            if(!clip.contains(bounds))continue;
                            QTest::mousePress(&view,Qt::LeftButton,Qt::NoModifier,bounds.center().toPoint(),20);
                            pressed=true;break;
                        }
                        if(!pressed){app.exit(31);return;}
                    }
                    ++nextAction;view.resize(view.width()+1,view.height());return;
                }
                if(label=="epoch:replay"){
                    if(rememberedEpochAction.isEmpty()||rememberedEpochAction.value("token")==bridge.token()||
                       !bridge.probeEpochAction(rememberedEpochAction,"RejectedStale")){app.exit(31);return;}
                    ++nextAction;waiting=true;return;
                }
                const bool remember=label.startsWith("epoch:remember:");
                const bool disabled=label.startsWith("epoch:disabled:");
                const bool partial=label=="epoch:partial";
                if(!remember&&!disabled&&!partial){app.exit(31);return;}
                QJsonObject target;
                for(const auto &entry:bridge.rows()){
                    const auto row=entry.toMap();
                    if(row.value("kind").toString()!="command"||!row.value("scrolling").toBool())continue;
                    auto *native=findVisualItem(view.rootObject(),QStringLiteral("native-action-")+row.value("node").toString());
                    if(!native)continue;
                    const auto bounds=native->mapRectToScene(QRectF(0,0,native->width(),native->height()));
                    const auto overlap=bounds.intersected(clip);
                    auto *ax=QAccessible::queryAccessibleInterface(native);
                    if(!ax||ax->text(QAccessible::Name)!=row.value("label").toString())continue;
                    if(remember&&(row.value("label").toString()!=label.mid(15)||!native->isEnabled()||!clip.contains(bounds)))continue;
                    if(disabled&&(row.value("label").toString()!=label.mid(15)||native->isEnabled()||!clip.contains(bounds)))continue;
                    if(partial&&(!native->isEnabled()||overlap.isEmpty()||clip.contains(bounds)))continue;
                    target={{"token",bridge.token()},{"context",bridge.strictContextToken()},{"node",row.value("node").toDouble()},{"generation",row.value("generation").toDouble()}};
                    qInfo()<<"actual native epoch probe target"<<row.value("label")<<bounds<<"clip"<<clip<<"enabled"<<native->isEnabled();
                    break;
                }
                if(target.isEmpty()){qCritical()<<"native epoch probe target unavailable"<<label;app.exit(31);return;}
                ++nextAction;
                if(remember){rememberedEpochAction=target;QTimer::singleShot(0,&app,[&]{driveExact();});return;}
                if(!bridge.probeEpochAction(target,"RejectedUnavailable")){app.exit(31);return;}
                waiting=true;return;
            }
            if(label.startsWith("wait:")){
                bool ok=false;
                const int ms=label.mid(5).toInt(&ok);
                if(!ok || ms<0 || ms>5000){app.exit(23);return;}
                ++nextAction;
                waiting=true;
                QTimer::singleShot(ms,&app,[&]{waiting=false;driveExact();});
                return;
            }
            if(label=="scroll:bottom"||label=="scroll:top"||label=="scroll:bottom-normal"||label=="scroll:top-normal"||label=="scroll:once-normal"||label=="scroll:once-touch-normal"){
                const bool touchDrag=label=="scroll:once-touch-normal";
                const bool once=label=="scroll:once-normal"||touchDrag;
                if(once&&(!bridge.strictEpoch()||qgetenv("EXACT_WATCH_SCROLL_EPOCH_LAB")!="1")){app.exit(31);return;}
                const bool normal=label.endsWith("-normal");
                const bool toBottom=once||label.startsWith("scroll:bottom");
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
                const bool paced=bridge.strictEpoch()||qgetenv("EXACT_WATCH_CONTOUR_PROFILE")=="1";
                if(once){
                    strictOnceStartOffset=offset;strictOnceExpectedPoint=a;
                    strictOnceBeginBefore=bridge.observedBeginRequests();strictOnceRecoveryBefore=bridge.observedRecoveryStarts();
                    strictOnceExpectedDevice=touchDrag?QInputDevice::DeviceType::TouchScreen:QInputDevice::DeviceType::Mouse;
                    ++nextAction;
                }
                nativeDragInProgress=paced;
                static auto *dragTouchDevice=QTest::createTouchDevice(QInputDevice::DeviceType::TouchScreen);
                auto touchSequence=QTest::touchEvent(&view,dragTouchDevice,false);
                if(touchDrag)touchSequence.press(0,a,&view).commit();
                else QTest::mousePress(&view,Qt::LeftButton,Qt::NoModifier,a,10);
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
                    if(touchDrag)touchSequence.move(0,a+(b-a)*i/steps,&view).commit();
                    else QTest::mouseMove(&view,a+(b-a)*i/steps,eventDelta);
                    if(paced){
                        auto *portItem=findVisualItem(view.rootObject(),QStringLiteral("native-scroll-port"));
                        if(!portItem){qCritical()<<"paced native pointer gesture lost scroll viewport";app.exit(31);return;}
                        qInfo()<<"actual paced native pointer sample"<<i<<"elapsed_ms"<<dragClock.elapsed()
                            <<"event_delta_ms"<<eventDelta<<"content_y"<<portItem->property("contentY").toDouble();
                    }
                }
                if(touchDrag)touchSequence.release(0,b,&view).commit();
                else QTest::mouseRelease(&view,Qt::LeftButton,Qt::NoModifier,b,paced?int(qMax<qint64>(1,dragClock.elapsed()-previousMs)):10);
                const auto actualMs=dragClock.elapsed();
                if(paced && actualMs<qint64(steps)*stepDelay){qCritical()<<"native pointer gesture elapsed less than requested real pace";app.exit(31);return;}
                nativeDragInProgress=false;
                qInfo()<<"actual native scroll drag"<<(touchDrag?"touchscreen":"mouse")<<a<<b<<"pace"<<(normal?"normal":"fast")<<"actual_ms"<<actualMs;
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
    QObject::connect(&bridge,&PairBridge::epochProbeFinished,&app,[&]{waiting=false;driveExact();});
    QObject::connect(&bridge,&PairBridge::strictMotionReady,&app,[&]{driveExact();});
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
