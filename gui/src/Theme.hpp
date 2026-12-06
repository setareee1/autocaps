#pragma once

#include <QApplication>
#include <QPalette>
#include <QStyleFactory>
#include <QStyleHints>

namespace autocaps {

inline bool isSystemDark() {
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
    return QGuiApplication::styleHints()->colorScheme() == Qt::ColorScheme::Dark;
#else
    return QApplication::palette().color(QPalette::Window).lightness() < 128;
#endif
}

inline void applyTheme(QApplication& app, const QString& themeMode) {
    app.setStyle(QStyleFactory::create("Fusion"));

    bool dark = false;
    if (themeMode == "dark") {
        dark = true;
    } else if (themeMode == "light") {
        dark = false;
    } else {
        dark = isSystemDark();
    }

    QPalette pal;
    if (dark) {
        pal.setColor(QPalette::Window, QColor(24, 24, 27));
        pal.setColor(QPalette::WindowText, QColor(244, 244, 245));
        pal.setColor(QPalette::Base, QColor(32, 32, 36));
        pal.setColor(QPalette::AlternateBase, QColor(39, 39, 42));
        pal.setColor(QPalette::ToolTipBase, QColor(39, 39, 42));
        pal.setColor(QPalette::ToolTipText, QColor(244, 244, 245));
        pal.setColor(QPalette::Text, QColor(244, 244, 245));
        pal.setColor(QPalette::Button, QColor(39, 39, 42));
        pal.setColor(QPalette::ButtonText, QColor(244, 244, 245));
        pal.setColor(QPalette::BrightText, Qt::white);
        pal.setColor(QPalette::Highlight, QColor(22, 163, 74));
        pal.setColor(QPalette::HighlightedText, Qt::white);
        pal.setColor(QPalette::PlaceholderText, QColor(161, 161, 170));
        pal.setColor(QPalette::Mid, QColor(63, 63, 70));
    } else {
        pal.setColor(QPalette::Window, QColor(248, 250, 252));
        pal.setColor(QPalette::WindowText, QColor(15, 23, 42));
        pal.setColor(QPalette::Base, QColor(255, 255, 255));
        pal.setColor(QPalette::AlternateBase, QColor(241, 245, 249));
        pal.setColor(QPalette::ToolTipBase, QColor(255, 255, 255));
        pal.setColor(QPalette::ToolTipText, QColor(15, 23, 42));
        pal.setColor(QPalette::Text, QColor(15, 23, 42));
        pal.setColor(QPalette::Button, QColor(241, 245, 249));
        pal.setColor(QPalette::ButtonText, QColor(15, 23, 42));
        pal.setColor(QPalette::BrightText, Qt::white);
        pal.setColor(QPalette::Highlight, QColor(22, 163, 74));
        pal.setColor(QPalette::HighlightedText, Qt::white);
        pal.setColor(QPalette::PlaceholderText, QColor(100, 116, 139));
        pal.setColor(QPalette::Mid, QColor(203, 213, 225));
    }
    app.setPalette(pal);

    const QString border = dark ? "#3f3f46" : "#cbd5e1";
    const QString cardBg = dark ? "#202024" : "#ffffff";
    const QString muted = dark ? "#a1a1aa" : "#475569";
    const QString inputBg = dark ? "#18181b" : "#f8fafc";
    const QString hoverBg = dark ? "#2e2e34" : "#e2e8f0";

    const QString qss = QString(R"(
        QWidget {
            font-size: 13px;
        }
        QGroupBox, QFrame#card {
            background-color: %1;
            border: 1px solid %2;
            border-radius: 10px;
            margin-top: 8px;
            padding: 10px;
        }
        QGroupBox::title {
            subcontrol-origin: margin;
            left: 12px;
            padding: 0 4px;
            font-weight: 600;
            color: %3;
        }
        QLineEdit, QComboBox, QListWidget {
            background-color: %4;
            border: 1px solid %2;
            border-radius: 6px;
            padding: 5px 8px;
        }
        QPushButton {
            border: 1px solid %2;
            border-radius: 6px;
            padding: 5px 12px;
            font-weight: 500;
        }
        QPushButton:hover {
            background-color: %5;
        }
        QPushButton#primary {
            background-color: #16a34a;
            color: #ffffff;
            border: none;
        }
        QPushButton#primary:hover {
            background-color: #15803d;
        }
        QPushButton#danger {
            background-color: #dc2626;
            color: #ffffff;
            border: none;
        }
        QPushButton#danger:hover {
            background-color: #b91c1c;
        }
        QTabWidget::pane {
            border: none;
            margin-top: 4px;
        }
        QTabBar::tab {
            padding: 7px 14px;
            border-radius: 6px;
            margin-right: 4px;
        }
        QTabBar::tab:selected {
            background-color: %1;
            border: 1px solid %2;
            font-weight: 600;
        }
        QLabel#muted {
            color: %3;
            font-size: 12px;
        }
    )").arg(cardBg, border, muted, inputBg, hoverBg);

    app.setStyleSheet(qss);
}

}  // namespace autocaps
