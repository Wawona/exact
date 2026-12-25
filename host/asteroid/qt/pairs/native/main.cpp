#include <QGuiApplication>
#include <QQuickView>
#include <QQuickItem>
#include <QScreen>
#include <QTest>
#include <QQmlContext>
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
class PairBridge : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString token READ token NOTIFY changed)
    Q_PROPERTY(QVariantList rows READ rows NOTIFY changed)
public:
    QProcess process;
    QString token() const { return currentToken; }
    QVariantList rows() const { return currentRows; }
    bool ready() const { return !currentToken.isEmpty(); }
    void send(const QJsonObject &v) {
        process.write(QJsonDocument(v).toJson(QJsonDocument::Compact) + "\n");
    }
    Q_INVOKABLE void press(const QString &token, double node, double generation) {
        send({{"type","press"},{"token",token},{"node",node},{"generation",generation}});
    }
    Q_INVOKABLE void toggle(const QString &token, double node, double generation, bool checked) {
        send({{"type","toggle"},{"token",token},{"node",node},{"generation",generation},{"checked",checked}});
    }
    void acknowledge() {
        if (!ready() || currentToken == sentToken) return;
        sentToken = currentToken;
        send({{"type","ack"},{"token",sentToken}});
    }
    void receive() {
        while (process.canReadLine()) {
            const auto line=process.readLine();
            const auto doc=QJsonDocument::fromJson(line);
            const auto v=doc.object();
            if(v.value("type")=="scene") {
                currentToken=v.value("token").toString();
                currentRows=v.value("rows").toArray().toVariantList();
                emit changed();
            } else if(v.value("type")=="error") {
                qCritical() << v.value("message").toString(); QCoreApplication::exit(5);
            } else if(v.value("type")=="acked") {
                emit acknowledged(v.value("token").toString());
            } else if(v.value("type")=="result") {
                qInfo() << "native pair result" << v.value("status").toString();
            }
        }
    }
signals:
    void changed();
    void acknowledged(const QString &token);
private:
    QString currentToken, sentToken;
    QVariantList currentRows;
};
static QQuickItem *findVisualItem(QQuickItem *root,const QString &name) {
    if(!root) return nullptr;
    if(root->objectName()==name) return root;
    for(auto *child:root->childItems()){
        if(auto *found=findVisualItem(child,name))return found;
    }
    return nullptr;
}
int main(int argc,char **argv){
    QGuiApplication app(argc,argv);
    const auto args=app.arguments();
    PairBridge bridge;
    QQuickView view;
    view.setColor(Qt::black);
    view.setResizeMode(QQuickView::SizeRootObjectToView);
    view.resize(240,240);
    auto *screen=QGuiApplication::primaryScreen();
    if(!screen){qCritical()<<"native desktop screen unavailable";return 11;}
    qInfo()<<"native screen"<<screen->size()<<screen->availableSize()<<"DPR"<<screen->devicePixelRatio()<<"DPI"<<screen->logicalDotsPerInch();
    if(screen->availableSize()!=QSize(240,240) || screen->devicePixelRatio()!=1.0){qCritical()<<"reference requires actual 240x240 screen at DPR 1";return 12;}
    QString output, action;
    bool original=false, pressed=false;
    if(args.size()==4 && args[1]=="--original"){
        original=true;output=args[3];
        view.setSource(QUrl::fromLocalFile(args[2]));
    } else if((args.size()==5 || args.size()==6) && args[1]=="--exact") {
        output=args[4];
        if(args.size()==6) action=args[5];
        view.rootContext()->setContextProperty("pairBridge",&bridge);
        QObject::connect(&bridge.process,&QProcess::readyReadStandardOutput,&bridge,&PairBridge::receive);
        QObject::connect(&bridge.process,&QProcess::errorOccurred,&app,[&app]{app.exit(6);});
        QObject::connect(&bridge.process,&QProcess::finished,&app,[&app](int code){ if(code) app.exit(7);});
        bridge.process.setProcessChannelMode(QProcess::SeparateChannels);
        bridge.process.start(args[2],{args[3],"240x240","square"});
        view.setSource(QUrl(QStringLiteral("qrc:/pairs/native/ExactNativePair.qml")));
    } else return 1;
    if(view.status()!=QQuickView::Ready) return 2;
    const auto capture=[&view,&output,&app]{
        if(view.rootObject()) qInfo()<<"capture root geometry"<<view.rootObject()->width()<<view.rootObject()->height()<<"children"<<view.rootObject()->childItems().size();
        const QImage image=view.grabWindow();
        bool distinct=false;
        if(!image.isNull()){
            const QRgb first=image.pixel(0,0);
            for(int y=0;y<image.height()&&!distinct;++y) for(int x=0;x<image.width();++x) if(image.pixel(x,y)!=first){distinct=true;break;}
        }
        if(!distinct){qCritical()<<"uniform native frame refused";app.exit(10);return;}
        app.exit(image.save(output,"PNG")?0:3);
    };
    QObject::connect(&view,&QQuickView::frameSwapped,&app,[&]{
        if(original) QTimer::singleShot(100,&app,capture);
        else bridge.acknowledge();
    });
    QObject::connect(&bridge,&PairBridge::acknowledged,&app,[&](const QString &token){
        if(token!=bridge.token()) return;
        if(!action.isEmpty() && !pressed){
            pressed=true;
            const auto rows=bridge.rows();
            QVariantMap chosen;
            for(const auto &candidate: rows){
                const auto row=candidate.toMap();
                if(row.value("label").toString()==action){chosen=row;break;}
            }
            if(chosen.isEmpty()){app.exit(8);return;}
            const QString name=QStringLiteral("native-action-")+chosen.value("node").toString();
            auto *item=findVisualItem(view.rootObject(),name);
            if (!item || !item->isVisible() || item->width()<=0 || item->height()<=0){qCritical()<<"missing native target"<<name;app.exit(9);return;}
            const QPointF local=item->mapToScene(QPointF(item->width()/2,item->height()/2));
            qInfo()<<"native pointer target"<<name<<local;
            QTest::mouseClick(&view,Qt::LeftButton,Qt::NoModifier,local.toPoint(),20);
            return;
        }
        QTimer::singleShot(100,&app,capture);
    });
    QTimer::singleShot(15000,&app,[&app]{app.exit(4);});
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
