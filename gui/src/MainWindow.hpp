#pragma once

#include "ConfigManager.hpp"
#include "DbusClient.hpp"

#include <QCheckBox>
#include <QComboBox>
#include <QGroupBox>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QMainWindow>
#include <QPushButton>
#include <QTabWidget>

namespace autocaps {

class MainWindow : public QMainWindow {
    Q_OBJECT

public:
    explicit MainWindow(QWidget* parent = nullptr);

private slots:
    void onStatusUpdated(const DaemonStatusDto& status);
    void saveAndNotifyDaemon();
    void onLanguageChanged(int index);
    void onThemeChanged(int index);
    void onAutostartToggled(bool checked);
    void onAddExclusion();
    void onRemoveExclusion();
    void onToggleCurrentApp();
    void onAddPreset(const QStringList& classes);
    void onHotkeyChanged();
    void onCopyBind();
    void onSaveHyprlandConf();

private:
    void setupUi();
    void loadIntoUi();
    void retranslateUi();
    void updateStatusUi();
    void updateBindPreview();

    GuiConfig m_config;
    DaemonStatusDto m_status;
    DbusClient* m_dbus = nullptr;
    bool m_updatingUi = false;

    // Header & status card
    QLabel* m_titleLabel = nullptr;
    QLabel* m_subtitleLabel = nullptr;
    QLabel* m_statusBadge = nullptr;
    QLabel* m_serviceMetaLabel = nullptr;
    QLabel* m_errorLabel = nullptr;
    QPushButton* m_btnStart = nullptr;
    QPushButton* m_btnRestart = nullptr;
    QPushButton* m_btnEmergency = nullptr;

    QTabWidget* m_tabs = nullptr;

    // General tab
    QGroupBox* m_grpBehavior = nullptr;
    QCheckBox* m_chkEnabled = nullptr;
    QCheckBox* m_chkAfterSentence = nullptr;
    QCheckBox* m_chkAfterEnter = nullptr;
    QCheckBox* m_chkOnFocus = nullptr;
    QCheckBox* m_chkAfterEllipsis = nullptr;
    QCheckBox* m_chkIgnoreUrls = nullptr;

    QGroupBox* m_grpSystem = nullptr;
    QCheckBox* m_chkAutostart = nullptr;
    QLabel* m_lblLanguage = nullptr;
    QComboBox* m_cmbLanguage = nullptr;
    QLabel* m_lblTheme = nullptr;
    QComboBox* m_cmbTheme = nullptr;

    // Exclusions tab
    QLabel* m_lblCurrWinTitle = nullptr;
    QLabel* m_lblCurrWinClass = nullptr;
    QPushButton* m_btnToggleCurrWin = nullptr;
    QLabel* m_lblExcludedClasses = nullptr;
    QListWidget* m_listExclusions = nullptr;
    QLineEdit* m_editNewClass = nullptr;
    QPushButton* m_btnAddClass = nullptr;
    QPushButton* m_btnRemoveClass = nullptr;
    QLabel* m_lblPresets = nullptr;
    QPushButton* m_btnPresetTerms = nullptr;
    QPushButton* m_btnPresetIdes = nullptr;
    QPushButton* m_btnPresetPasswords = nullptr;
    QPushButton* m_btnPresetGames = nullptr;
    QLabel* m_lblAbbrev = nullptr;
    QLineEdit* m_editAbbrev = nullptr;

    // Hotkey & Security tab
    QGroupBox* m_grpHotkey = nullptr;
    QLabel* m_lblModifiers = nullptr;
    QCheckBox* m_modSuper = nullptr;
    QCheckBox* m_modCtrl = nullptr;
    QCheckBox* m_modAlt = nullptr;
    QCheckBox* m_modShift = nullptr;
    QLabel* m_lblKey = nullptr;
    QLineEdit* m_editHotkeyKey = nullptr;
    QLabel* m_lblBindPreview = nullptr;
    QLineEdit* m_editBindPreview = nullptr;
    QPushButton* m_btnCopyBind = nullptr;
    QPushButton* m_btnApplyHypr = nullptr;
    QLabel* m_lblHyprFeedback = nullptr;

    QGroupBox* m_grpSecurity = nullptr;
    QLabel* m_lblSecurityNote = nullptr;
    QLabel* m_lblConfigPath = nullptr;
};

}  // namespace autocaps
