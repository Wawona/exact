#include <QGuiApplication>
#include <QImage>
#include <QQuickView>
#include <QTimer>
#include <QUrl>

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    QQuickView view;
    view.setResizeMode(QQuickView::SizeRootObjectToView);
    view.setSource(QUrl(QStringLiteral("qrc:/lab/main.qml")));
    if (view.status() != QQuickView::Ready)
        return 2;

    // Actual Wayland watchdog/default fullscreen. A capture is a native
    // Qt scene frame only; never synthesize a screenshot on failure.
    const auto args = app.arguments();
    if (args.size() == 3 && args.at(1) == QStringLiteral("--capture")) {
        const auto path = args.at(2);
        QObject::connect(&view, &QQuickView::frameSwapped, &app, [&view, &app, path] {
            QTimer::singleShot(0, &app, [&view, &app, path] {
                const QImage image = view.grabWindow();
                app.exit(!image.isNull() && image.save(path, "PNG") ? 0 : 3);
            });
        }, Qt::SingleShotConnection);
        QTimer::singleShot(15000, &app, [&app] { app.exit(4); });
    } else if (args.size() != 1) {
        return 1;
    }

    view.showFullScreen();
    return app.exec();
}
