// Independent hosted comparison harness. It builds and runs the unmodified
// pinned GPL stock controller/QML in a disposable separate executable;
// no upstream source or assets are incorporated into Exact.
#include <QGuiApplication>
#include <QQuickView>
#include <QQuickItem>
#include <QScreen>
#include <QImage>
#include <QDir>
#include <QFileInfo>
#include <QTemporaryDir>
#include <QSettings>
#include <QTest>
#include <QQmlEngine>
#include <QDebug>
#include <memory>
#include "StopwatchController.h"

int main(int argc, char **argv) {
    qputenv("QSG_RENDER_LOOP", "basic");
    QGuiApplication app(argc, argv);
    const auto args=app.arguments();
    if (args.size()!=3) return 2;
    QTemporaryDir settings;
    if (!settings.isValid()) return 3;
    QSettings::setDefaultFormat(QSettings::IniFormat);
    QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, settings.path());
    QCoreApplication::setOrganizationName("ExactStockComparison");
    QCoreApplication::setApplicationName("AsteroidStopwatchProbe");
    // The real original QObject, including actual CLOCK_BOOTTIME and QSettings.
    std::unique_ptr<StopwatchController> stopwatch(
        qobject_cast<StopwatchController*>(StopwatchController::qmlInstance(nullptr,nullptr)));
    if(!stopwatch) return 3;
    qmlRegisterSingletonInstance("org.asteroid.stopwatch", 1, 0, "Stopwatch", stopwatch.get());
    QQuickView view;
    view.setColor(Qt::black);
    view.setResizeMode(QQuickView::SizeRootObjectToView);
    const QSize size=QGuiApplication::primaryScreen()->availableSize();
    if (size.width()<120 || size.height()<120 || QGuiApplication::primaryScreen()->devicePixelRatio()!=1) return 4;
    view.resize(size);
    view.setSource(QUrl::fromLocalFile(args[1]));
    if (view.status()!=QQuickView::Ready) { qCritical()<<view.errors(); return 5; }
    view.show();
    QTest::qWait(150);
    const QDir output(args[2]);
    const auto capture=[&](const QString &name,const QString &state) {
        const auto observed=view.rootObject()->property("swState").toString();
        qInfo()<<"stock stopwatch state"<<name<<observed<<"elapsed milliseconds"<<stopwatch->elapsed()<<"running"<<stopwatch->running();
        if (observed!=state) return false;
        const QImage image=view.grabWindow();
        if (image.isNull() || image.size()!=size) return false;
        return image.save(output.filePath(name+".png"),"PNG");
    };
    if (stopwatch->elapsed()!=-1 || !capture("stock-stopwatch-initial","zero")) return 6;
    const QPoint center(size.width()/2,size.height()/2);
    QTest::mouseClick(&view,Qt::LeftButton,Qt::NoModifier,center,10);
    QTest::qWait(1200);
    if (stopwatch->elapsed()<1000 || !stopwatch->running() || !capture("stock-stopwatch-running","running")) return 7;
    QTest::mouseClick(&view,Qt::LeftButton,Qt::NoModifier,center,10);
    QTest::qWait(70);
    const auto stopped=stopwatch->elapsed();
    if (stopwatch->running() || stopped<1000 || !capture("stock-stopwatch-paused","paused")) return 8;
    QTest::qWait(150);
    if (stopwatch->elapsed()!=stopped) return 9;
    QTest::mouseClick(&view,Qt::LeftButton,Qt::NoModifier,QPoint(size.width()/2,static_cast<int>(size.height()*0.78)),10);
    QTest::qWait(70);
    if (stopwatch->elapsed()!=-1 || !capture("stock-stopwatch-reset","zero")) return 10;
    if(qEnvironmentVariableIntValue("EXACT_STOCK_LAP_PROBE")!=1)return 0;
    // Separate stock-only navigation/recording baseline. Real pointer
    // contacts drive the original ListView and stock lap-record control.
    QTest::mouseClick(&view,Qt::LeftButton,Qt::NoModifier,center,10);
    const auto swipe=[&](bool left){
        const QPoint a(size.width()*(left?0.78:0.22),size.height()/2);
        const QPoint b(size.width()*(left?0.22:0.78),size.height()/2);
        QTest::mousePress(&view,Qt::LeftButton,Qt::NoModifier,a,20);
        for(int i=1;i<=8;++i) QTest::mouseMove(&view,a+(b-a)*i/8,20);
        QTest::mouseRelease(&view,Qt::LeftButton,Qt::NoModifier,b,20);
        QTest::qWait(650);
    };
    swipe(true);
    const QPoint lapControl(size.width()/2,static_cast<int>(size.height()*0.20));
    QTest::mouseClick(&view,Qt::LeftButton,Qt::NoModifier,lapControl,10);
    QTest::qWait(300);
    QTest::mouseClick(&view,Qt::LeftButton,Qt::NoModifier,lapControl,10);
    QTest::qWait(150);
    const auto laps=stopwatch->laps();
    if(laps.size()!=2 || laps[0].toLongLong()<=laps[1].toLongLong() || laps[1].toLongLong()<=0) {
        qCritical()<<"stock native lap gesture/record failed"<<laps;return 11;
    }
    qInfo()<<"stock native lap records"<<laps[0].toLongLong()<<laps[1].toLongLong();
    if(!capture("stock-stopwatch-laps","running"))return 12;
    swipe(false);
    QTest::mouseClick(&view,Qt::LeftButton,Qt::NoModifier,center,10);
    QTest::qWait(80);
    if(stopwatch->running()||stopwatch->laps()!=laps)return 13;
    return 0;
}
