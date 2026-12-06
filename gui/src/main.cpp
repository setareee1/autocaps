#include "MainWindow.hpp"

#include <QApplication>
#include <QFileInfo>
#include <QIcon>
#include <QLocalServer>
#include <QLocalSocket>

int main(int argc, char* argv[]) {
    QApplication app(argc, argv);
    app.setApplicationName("autocaps-gui");
    app.setApplicationDisplayName("AutoCaps");
    app.setApplicationVersion("0.2.1");
    app.setDesktopFileName("autocaps");

    QIcon appIcon = QIcon::fromTheme("autocaps");
    if (appIcon.isNull()) {
        const QString icoPath = QApplication::applicationDirPath() + "/autocaps.ico";
        if (QFileInfo::exists(icoPath)) {
            appIcon = QIcon(icoPath);
        }
    }
    if (!appIcon.isNull()) {
        app.setWindowIcon(appIcon);
    }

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
