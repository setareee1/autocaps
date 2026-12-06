#include "MainWindow.hpp"

#include <QApplication>
#include <QIcon>
#include <QLocalServer>
#include <QLocalSocket>

int main(int argc, char* argv[]) {
    QApplication app(argc, argv);
    app.setApplicationName("autocaps-gui");
    app.setApplicationDisplayName("AutoCaps");
    app.setDesktopFileName("autocaps");
    app.setWindowIcon(QIcon::fromTheme("autocaps"));

    // Single-instance guard over local socket
    const QString serverName = QStringLiteral("autocaps-gui-instance");
    {
        QLocalSocket probe;
        probe.connectToServer(serverName);
        if (probe.waitForConnected(200)) {
            probe.write("RAISE");
            probe.waitForBytesWritten(200);
            return 0;
        }
    }

    QLocalServer server;
    QLocalServer::removeServer(serverName);
    server.listen(serverName);

    autocaps::MainWindow win;
    QObject::connect(&server, &QLocalServer::newConnection, &win, [&]() {
        if (auto* sock = server.nextPendingConnection()) {
            sock->deleteLater();
        }
        win.show();
        win.raise();
        win.activateWindow();
    });

    win.show();
    return app.exec();
}
