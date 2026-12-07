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
#include <QProcess>
#include <QProgressBar>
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
    void onCheckUpdatesClicked();
    void onDownloadUpdateClicked();
    void onSkipUpdateClicked();
    void onClearSkippedClicked();

private:
    void setupUi();
    void loadIntoUi();
    void retranslateUi();
    void updateStatusUi();
    void updateBindPreview();
    void updateUpdatesTabUi();
    void checkUpdatesViaCli(bool force);
    QString resolveAutocapsCliPath() const;
    void applyProgressStage(int pct, const QString& stage);

    GuiConfig m_config;
    DaemonStatusDto m_status;
    DbusClient* m_dbus = nullptr;
    QProcess* m_checkProc = nullptr;
    QProcess* m_installProc = nullptr;
    bool m_updatingUi = false;
    bool m_guiCheckingUpdates = false;
    bool m_installingUpdate = false;
    int m_installProgressPct = 0;
    QString m_installStageText;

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

    // Smart Input tab
    QGroupBox* m_grpSmartInput = nullptr;
    QCheckBox* m_chkFixCapsLock = nullptr;
    QCheckBox* m_chkTypoQuotes = nullptr;
    QCheckBox* m_chkEmDash = nullptr;
    QCheckBox* m_chkTypoEllipsis = nullptr;
    QLabel* m_lblSmartInputNote = nullptr;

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

    // Updates tab
    QGroupBox* m_grpUpdates = nullptr;
    QCheckBox* m_chkAutoUpdates = nullptr;
    QLabel* m_lblCurrentVerTitle = nullptr;
    QLabel* m_lblCurrentVerValue = nullptr;
    QLabel* m_lblAvailableVerTitle = nullptr;
    QLabel* m_lblAvailableVerValue = nullptr;
    QLabel* m_lblLastCheckTitle = nullptr;
    QLabel* m_lblLastCheckValue = nullptr;
    QLabel* m_lblUpdStatusTitle = nullptr;
    QLabel* m_lblUpdStatusValue = nullptr;
    QProgressBar* m_updProgressBar = nullptr;
    QPushButton* m_btnCheckUpdates = nullptr;
    QPushButton* m_btnDownloadUpdate = nullptr;
    QPushButton* m_btnSkipUpdate = nullptr;
    QPushButton* m_btnClearSkip = nullptr;
    QLabel* m_lblUpdatesPrivacy = nullptr;

    QLabel* m_lblConfigPath = nullptr;
};

}  // namespace autocaps
