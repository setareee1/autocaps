#include "MainWindow.hpp"
#include "ConfigManager.hpp"
#include "Theme.hpp"

#include <QApplication>
#include <QFileInfo>
#include <QIcon>
#include <QInputDialog>
#include <QLineEdit>
#include <QLocalServer>
#include <QLocalSocket>
#include <cstdio>

int main(int argc, char* argv[]) {
    QApplication app(argc, argv);
    app.setApplicationName("autocaps-gui");
    app.setApplicationDisplayName("AutoCaps");
    app.setApplicationVersion("0.2.2");
    app.setDesktopFileName("autocaps");

    // Lightweight SUDO_ASKPASS mode for graphical updates without running the main GUI as root.
    if (argc >= 2 && QString::fromUtf8(argv[1]) == QLatin1String("--askpass")) {
        const autocaps::GuiConfig cfg = autocaps::ConfigManager::loadOrCreateDefault();
        autocaps::applyTheme(app, cfg.theme);
        const QString prompt = argc >= 3
            ? QString::fromUtf8(argv[2])
            : (cfg.language == "ru"
                   ? QStringLiteral("Введите пароль администратора для обновления AutoCaps:")
                   : QStringLiteral("Enter administrator password to update AutoCaps:"));
        bool ok = false;
        QString pass = QInputDialog::getText(
            nullptr,
            QStringLiteral("AutoCaps"),
            prompt,
            QLineEdit::Password,
            QString(),
            &ok);
        if (!ok) {
            return 1;
        }
        QByteArray utf8 = pass.toUtf8();
        std::fwrite(utf8.constData(), 1, static_cast<size_t>(utf8.size()), stdout);
        std::fputc('\n', stdout);
        std::fflush(stdout);
        utf8.fill('\0');
        pass.fill(QChar(0));
        return 0;
    }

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
