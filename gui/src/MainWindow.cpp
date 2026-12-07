#include "MainWindow.hpp"
#include "I18n.hpp"
#include "Theme.hpp"

#include <QApplication>
#include <QClipboard>
#include <QCoreApplication>
#include <QDateTime>
#include <QDir>
#include <QFileInfo>
#include <QFormLayout>
#include <QFrame>
#include <QHBoxLayout>
#include <QIcon>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMessageBox>
#include <QSignalBlocker>
#include <QStandardPaths>
#include <QTimer>
#include <QVBoxLayout>

namespace autocaps {

MainWindow::MainWindow(QWidget* parent)
    : QMainWindow(parent), m_config(ConfigManager::loadOrCreateDefault()) {
    m_dbus = new DbusClient(this);
    connect(m_dbus, &DbusClient::statusUpdated, this, &MainWindow::onStatusUpdated);

    setupUi();
    applyTheme(*qApp, m_config.theme);
    loadIntoUi();
    retranslateUi();

    m_status = m_dbus->fetchStatus();
    if (!m_status.running && !m_config.last_known_version.isEmpty()) {
        m_status.latest_version = m_config.last_known_version;
    }
    updateStatusUi();

    setMinimumSize(600, 560);
    resize(640, 620);
}

void MainWindow::setupUi() {
    auto* central = new QWidget(this);
    auto* root = new QVBoxLayout(central);
    root->setContentsMargins(14, 14, 14, 12);
    root->setSpacing(10);

    // Header row
    auto* headerLayout = new QHBoxLayout();
    auto* titleCol = new QVBoxLayout();
    titleCol->setSpacing(2);
    m_titleLabel = new QLabel(this);
    m_titleLabel->setStyleSheet("font-size: 18px; font-weight: 700;");
    m_subtitleLabel = new QLabel(this);
    m_subtitleLabel->setObjectName("muted");
    titleCol->addWidget(m_titleLabel);
    titleCol->addWidget(m_subtitleLabel);

    m_statusBadge = new QLabel(this);
    m_statusBadge->setAlignment(Qt::AlignCenter);
    m_statusBadge->setStyleSheet("padding: 4px 10px; border-radius: 10px; font-weight: 600;");

    headerLayout->addLayout(titleCol, 1);
    headerLayout->addWidget(m_statusBadge, 0, Qt::AlignVCenter);
    root->addLayout(headerLayout);

    // Service status card
    auto* serviceCard = new QFrame(this);
    serviceCard->setObjectName("card");
    auto* cardLayout = new QVBoxLayout(serviceCard);
    cardLayout->setContentsMargins(10, 8, 10, 8);
    cardLayout->setSpacing(6);

    m_serviceMetaLabel = new QLabel(this);
    m_serviceMetaLabel->setWordWrap(true);
    cardLayout->addWidget(m_serviceMetaLabel);

    m_errorLabel = new QLabel(this);
    m_errorLabel->setWordWrap(true);
    m_errorLabel->setStyleSheet("color: #ef4444; font-size: 12px;");
    m_errorLabel->setVisible(false);
    cardLayout->addWidget(m_errorLabel);

    auto* svcBtns = new QHBoxLayout();
    m_btnStart = new QPushButton(this);
    m_btnStart->setObjectName("primary");
    m_btnRestart = new QPushButton(this);
    m_btnEmergency = new QPushButton(this);
    m_btnEmergency->setObjectName("danger");
    svcBtns->addWidget(m_btnStart);
    svcBtns->addWidget(m_btnRestart);
    svcBtns->addStretch();
    svcBtns->addWidget(m_btnEmergency);
    cardLayout->addLayout(svcBtns);
    root->addWidget(serviceCard);

    connect(m_btnStart, &QPushButton::clicked, this, [this]() { m_dbus->startDaemon(); });
    connect(m_btnRestart, &QPushButton::clicked, this, [this]() { m_dbus->restartDaemon(); });
    connect(m_btnEmergency, &QPushButton::clicked, this, [this]() {
        if (m_status.emergency_paused) {
            m_dbus->resumeGrab();
        } else {
            m_dbus->emergencyUngrab();
        }
    });

    // Tabs
    m_tabs = new QTabWidget(this);

    // --- Tab 1: General ---
    auto* tabGeneral = new QWidget(this);
    auto* genLayout = new QVBoxLayout(tabGeneral);
    genLayout->setSpacing(10);

    m_grpBehavior = new QGroupBox(this);
    auto* behLayout = new QVBoxLayout(m_grpBehavior);
    behLayout->setSpacing(8);
    m_chkEnabled = new QCheckBox(this);
    m_chkAfterSentence = new QCheckBox(this);
    m_chkAfterEnter = new QCheckBox(this);
    m_chkOnFocus = new QCheckBox(this);
    m_chkAfterEllipsis = new QCheckBox(this);
    m_chkIgnoreUrls = new QCheckBox(this);
    behLayout->addWidget(m_chkEnabled);
    behLayout->addWidget(m_chkAfterSentence);
    behLayout->addWidget(m_chkAfterEnter);
    behLayout->addWidget(m_chkOnFocus);
    behLayout->addWidget(m_chkAfterEllipsis);
    behLayout->addWidget(m_chkIgnoreUrls);

    for (auto* chk : {m_chkEnabled, m_chkAfterSentence, m_chkAfterEnter, m_chkOnFocus,
                      m_chkAfterEllipsis, m_chkIgnoreUrls}) {
        connect(chk, &QCheckBox::toggled, this, &MainWindow::saveAndNotifyDaemon);
    }

    m_grpSystem = new QGroupBox(this);
    auto* sysLayout = new QVBoxLayout(m_grpSystem);
    sysLayout->setSpacing(8);
    m_chkAutostart = new QCheckBox(this);
    connect(m_chkAutostart, &QCheckBox::toggled, this, &MainWindow::onAutostartToggled);

    auto* form = new QFormLayout();
    m_lblLanguage = new QLabel(this);
    m_cmbLanguage = new QComboBox(this);
    m_cmbLanguage->addItem("Русский", "ru");
    m_cmbLanguage->addItem("English", "en");
    connect(m_cmbLanguage, QOverload<int>::of(&QComboBox::currentIndexChanged),
            this, &MainWindow::onLanguageChanged);

    m_lblTheme = new QLabel(this);
    m_cmbTheme = new QComboBox(this);
    m_cmbTheme->addItem("", "system");
    m_cmbTheme->addItem("", "light");
    m_cmbTheme->addItem("", "dark");
    connect(m_cmbTheme, QOverload<int>::of(&QComboBox::currentIndexChanged),
            this, &MainWindow::onThemeChanged);

    form->addRow(m_lblLanguage, m_cmbLanguage);
    form->addRow(m_lblTheme, m_cmbTheme);
    sysLayout->addWidget(m_chkAutostart);
    sysLayout->addLayout(form);

    genLayout->addWidget(m_grpBehavior);
    genLayout->addWidget(m_grpSystem);
    genLayout->addStretch();

    // --- Tab 2: Smart Input ---
    auto* tabSmart = new QWidget(this);
    auto* smartRoot = new QVBoxLayout(tabSmart);
    smartRoot->setSpacing(10);

    m_grpSmartInput = new QGroupBox(this);
    auto* smartBox = new QVBoxLayout(m_grpSmartInput);
    smartBox->setSpacing(10);
    m_chkFixCapsLock = new QCheckBox(this);
    m_chkTypoQuotes = new QCheckBox(this);
    m_chkEmDash = new QCheckBox(this);
    m_chkTypoEllipsis = new QCheckBox(this);
    m_lblSmartInputNote = new QLabel(this);
    m_lblSmartInputNote->setObjectName("muted");
    m_lblSmartInputNote->setWordWrap(true);

    smartBox->addWidget(m_chkFixCapsLock);
    smartBox->addWidget(m_chkTypoQuotes);
    smartBox->addWidget(m_chkEmDash);
    smartBox->addWidget(m_chkTypoEllipsis);
    smartBox->addSpacing(6);
    smartBox->addWidget(m_lblSmartInputNote);

    for (auto* chk : {m_chkFixCapsLock, m_chkTypoQuotes, m_chkEmDash, m_chkTypoEllipsis}) {
        connect(chk, &QCheckBox::toggled, this, &MainWindow::saveAndNotifyDaemon);
    }

    smartRoot->addWidget(m_grpSmartInput);
    smartRoot->addStretch();

    // --- Tab 3: Exclusions ---
    auto* tabExcl = new QWidget(this);
    auto* exclLayout = new QVBoxLayout(tabExcl);
    exclLayout->setSpacing(8);

    auto* currWinCard = new QFrame(this);
    currWinCard->setObjectName("card");
    auto* currWinLayout = new QHBoxLayout(currWinCard);
    currWinLayout->setContentsMargins(10, 6, 10, 6);
    m_lblCurrWinTitle = new QLabel(this);
    m_lblCurrWinClass = new QLabel(this);
    m_lblCurrWinClass->setStyleSheet("font-weight: 600;");
    m_btnToggleCurrWin = new QPushButton(this);
    connect(m_btnToggleCurrWin, &QPushButton::clicked, this, &MainWindow::onToggleCurrentApp);
    currWinLayout->addWidget(m_lblCurrWinTitle);
    currWinLayout->addWidget(m_lblCurrWinClass, 1);
    currWinLayout->addWidget(m_btnToggleCurrWin);
    exclLayout->addWidget(currWinCard);

    m_lblExcludedClasses = new QLabel(this);
    exclLayout->addWidget(m_lblExcludedClasses);

    m_listExclusions = new QListWidget(this);
    m_listExclusions->setSelectionMode(QAbstractItemView::ExtendedSelection);
    exclLayout->addWidget(m_listExclusions, 1);

    auto* addRow = new QHBoxLayout();
    m_editNewClass = new QLineEdit(this);
    m_btnAddClass = new QPushButton(this);
    m_btnRemoveClass = new QPushButton(this);
    addRow->addWidget(m_editNewClass, 1);
    addRow->addWidget(m_btnAddClass);
    addRow->addWidget(m_btnRemoveClass);
    exclLayout->addLayout(addRow);

    connect(m_btnAddClass, &QPushButton::clicked, this, &MainWindow::onAddExclusion);
    connect(m_editNewClass, &QLineEdit::returnPressed, this, &MainWindow::onAddExclusion);
    connect(m_btnRemoveClass, &QPushButton::clicked, this, &MainWindow::onRemoveExclusion);

    auto* presetRow = new QHBoxLayout();
    m_lblPresets = new QLabel(this);
    m_btnPresetTerms = new QPushButton(this);
    m_btnPresetIdes = new QPushButton(this);
    m_btnPresetPasswords = new QPushButton(this);
    m_btnPresetGames = new QPushButton(this);
    presetRow->addWidget(m_lblPresets);
    presetRow->addWidget(m_btnPresetTerms);
    presetRow->addWidget(m_btnPresetIdes);
    presetRow->addWidget(m_btnPresetPasswords);
    presetRow->addWidget(m_btnPresetGames);
    presetRow->addStretch();
    exclLayout->addLayout(presetRow);

    connect(m_btnPresetTerms, &QPushButton::clicked, this, [this]() {
#ifdef Q_OS_WIN
        onAddPreset({"WindowsTerminal.exe", "OpenConsole.exe", "cmd.exe", "powershell.exe", "pwsh.exe"});
#else
        onAddPreset({"kitty", "Alacritty", "foot", "org.wezfurlong.wezterm", "com.mitchellh.ghostty", "konsole", "xterm"});
#endif
    });
    connect(m_btnPresetIdes, &QPushButton::clicked, this, [this]() {
#ifdef Q_OS_WIN
        onAddPreset({"Code.exe", "devenv.exe", "idea64.exe", "clion64.exe", "pycharm64.exe", "rustrover64.exe"});
#else
        onAddPreset({"code", "code-oss", "VSCodium", "dev.zed.Zed", "neovide", "jetbrains-idea", "jetbrains-clion", "jetbrains-pycharm", "jetbrains-rustrover"});
#endif
    });
    connect(m_btnPresetPasswords, &QPushButton::clicked, this, [this]() {
#ifdef Q_OS_WIN
        onAddPreset({"KeePassXC.exe", "KeePass.exe", "Bitwarden.exe", "1Password.exe", "consent.exe"});
#else
        onAddPreset({"org.keepassxc.KeePassXC", "Bitwarden", "1Password", "hyprpolkitagent", "polkit-kde-authentication-agent-1", "gcr-prompter", "pinentry"});
#endif
    });
    connect(m_btnPresetGames, &QPushButton::clicked, this, [this]() {
        onAddPreset({"gamescope", "steam_app_*", "lutris"});
    });

    m_lblAbbrev = new QLabel(this);
    m_editAbbrev = new QLineEdit(this);
    connect(m_editAbbrev, &QLineEdit::editingFinished, this, &MainWindow::saveAndNotifyDaemon);
    exclLayout->addWidget(m_lblAbbrev);
    exclLayout->addWidget(m_editAbbrev);

    // --- Tab 3: Hotkey & Security ---
    auto* tabHotkey = new QWidget(this);
    auto* hkLayout = new QVBoxLayout(tabHotkey);
    hkLayout->setSpacing(10);

    m_grpHotkey = new QGroupBox(this);
    auto* hkBox = new QVBoxLayout(m_grpHotkey);
    hkBox->setSpacing(8);

    auto* modsRow = new QHBoxLayout();
    m_lblModifiers = new QLabel(this);
#ifdef Q_OS_WIN
    m_modSuper = new QCheckBox("WIN", this);
#else
    m_modSuper = new QCheckBox("SUPER", this);
#endif
    m_modCtrl = new QCheckBox("CTRL", this);
    m_modAlt = new QCheckBox("ALT", this);
    m_modShift = new QCheckBox("SHIFT", this);
    modsRow->addWidget(m_lblModifiers);
    modsRow->addWidget(m_modSuper);
    modsRow->addWidget(m_modCtrl);
    modsRow->addWidget(m_modAlt);
    modsRow->addWidget(m_modShift);
    modsRow->addStretch();
    hkBox->addLayout(modsRow);

    auto* keyRow = new QHBoxLayout();
    m_lblKey = new QLabel(this);
    m_editHotkeyKey = new QLineEdit(this);
    m_editHotkeyKey->setMaximumWidth(140);
    keyRow->addWidget(m_lblKey);
    keyRow->addWidget(m_editHotkeyKey);
    keyRow->addStretch();
    hkBox->addLayout(keyRow);

    for (auto* chk : {m_modSuper, m_modCtrl, m_modAlt, m_modShift}) {
        connect(chk, &QCheckBox::toggled, this, &MainWindow::onHotkeyChanged);
    }
    connect(m_editHotkeyKey, &QLineEdit::textEdited, this, &MainWindow::onHotkeyChanged);

    m_lblBindPreview = new QLabel(this);
    m_editBindPreview = new QLineEdit(this);
    m_editBindPreview->setReadOnly(true);

    auto* bindActions = new QHBoxLayout();
    m_btnCopyBind = new QPushButton(this);
    m_btnApplyHypr = new QPushButton(this);
    m_btnApplyHypr->setObjectName("primary");
#ifdef Q_OS_WIN
    m_btnApplyHypr->setVisible(false);
#endif
    bindActions->addWidget(m_btnCopyBind);
    bindActions->addWidget(m_btnApplyHypr);
    bindActions->addStretch();

    m_lblHyprFeedback = new QLabel(this);
    m_lblHyprFeedback->setObjectName("muted");
    m_lblHyprFeedback->setWordWrap(true);

    connect(m_btnCopyBind, &QPushButton::clicked, this, &MainWindow::onCopyBind);
    connect(m_btnApplyHypr, &QPushButton::clicked, this, &MainWindow::onSaveHyprlandConf);

    hkBox->addWidget(m_lblBindPreview);
    hkBox->addWidget(m_editBindPreview);
    hkBox->addLayout(bindActions);
    hkBox->addWidget(m_lblHyprFeedback);

    m_grpSecurity = new QGroupBox(this);
    auto* secLayout = new QVBoxLayout(m_grpSecurity);
    m_lblSecurityNote = new QLabel(this);
    m_lblSecurityNote->setWordWrap(true);
    secLayout->addWidget(m_lblSecurityNote);

    hkLayout->addWidget(m_grpHotkey);
    hkLayout->addWidget(m_grpSecurity);
    hkLayout->addStretch();

    // --- Tab 5: Updates ---
    auto* tabUpdates = new QWidget(this);
    auto* updRoot = new QVBoxLayout(tabUpdates);
    updRoot->setSpacing(10);

    m_grpUpdates = new QGroupBox(this);
    auto* updBox = new QVBoxLayout(m_grpUpdates);
    updBox->setSpacing(10);

    m_chkAutoUpdates = new QCheckBox(this);
    connect(m_chkAutoUpdates, &QCheckBox::toggled, this, &MainWindow::saveAndNotifyDaemon);
    updBox->addWidget(m_chkAutoUpdates);

    auto* updForm = new QFormLayout();
    m_lblCurrentVerTitle = new QLabel(this);
    m_lblCurrentVerValue = new QLabel(this);
    m_lblCurrentVerValue->setStyleSheet("font-weight: 600;");
    m_lblAvailableVerTitle = new QLabel(this);
    m_lblAvailableVerValue = new QLabel(this);
    m_lblAvailableVerValue->setStyleSheet("font-weight: 600;");
    m_lblLastCheckTitle = new QLabel(this);
    m_lblLastCheckValue = new QLabel(this);
    m_lblUpdStatusTitle = new QLabel(this);
    m_lblUpdStatusValue = new QLabel(this);
    m_lblUpdStatusValue->setWordWrap(true);
    updForm->addRow(m_lblCurrentVerTitle, m_lblCurrentVerValue);
    updForm->addRow(m_lblAvailableVerTitle, m_lblAvailableVerValue);
    updForm->addRow(m_lblLastCheckTitle, m_lblLastCheckValue);
    updForm->addRow(m_lblUpdStatusTitle, m_lblUpdStatusValue);
    updBox->addLayout(updForm);

    m_updProgressBar = new QProgressBar(this);
    m_updProgressBar->setRange(0, 100);
    m_updProgressBar->setValue(0);
    m_updProgressBar->setTextVisible(true);
    m_updProgressBar->setVisible(false);
    updBox->addWidget(m_updProgressBar);

    auto* updBtns = new QHBoxLayout();
    m_btnCheckUpdates = new QPushButton(this);
    m_btnCheckUpdates->setObjectName("primary");
    m_btnDownloadUpdate = new QPushButton(this);
    m_btnDownloadUpdate->setObjectName("primary");
    m_btnDownloadUpdate->setVisible(false);
    m_btnSkipUpdate = new QPushButton(this);
    m_btnSkipUpdate->setVisible(false);
    m_btnClearSkip = new QPushButton(this);
    m_btnClearSkip->setVisible(false);
    updBtns->addWidget(m_btnCheckUpdates);
    updBtns->addWidget(m_btnDownloadUpdate);
    updBtns->addWidget(m_btnSkipUpdate);
    updBtns->addWidget(m_btnClearSkip);
    updBtns->addStretch();
    updBox->addLayout(updBtns);

    connect(m_btnCheckUpdates, &QPushButton::clicked, this, &MainWindow::onCheckUpdatesClicked);
    connect(m_btnDownloadUpdate, &QPushButton::clicked, this, &MainWindow::onDownloadUpdateClicked);
    connect(m_btnSkipUpdate, &QPushButton::clicked, this, &MainWindow::onSkipUpdateClicked);
    connect(m_btnClearSkip, &QPushButton::clicked, this, &MainWindow::onClearSkippedClicked);

    m_lblUpdatesPrivacy = new QLabel(this);
    m_lblUpdatesPrivacy->setObjectName("muted");
    m_lblUpdatesPrivacy->setWordWrap(true);
    updBox->addWidget(m_lblUpdatesPrivacy);

    updRoot->addWidget(m_grpUpdates);
    updRoot->addStretch();

    m_tabs->addTab(tabGeneral, "");
    m_tabs->addTab(tabSmart, "");
    m_tabs->addTab(tabExcl, "");
    m_tabs->addTab(tabHotkey, "");
    m_tabs->addTab(tabUpdates, "");
    root->addWidget(m_tabs, 1);

    m_lblConfigPath = new QLabel(this);
    m_lblConfigPath->setObjectName("muted");
    root->addWidget(m_lblConfigPath);

    setCentralWidget(central);
}

void MainWindow::loadIntoUi() {
    m_updatingUi = true;
    QSignalBlocker b1(m_chkEnabled);
    QSignalBlocker b2(m_chkAfterSentence);
    QSignalBlocker b3(m_chkAfterEnter);
    QSignalBlocker b4(m_chkOnFocus);
    QSignalBlocker b5(m_chkAfterEllipsis);
    QSignalBlocker b6(m_chkIgnoreUrls);
    QSignalBlocker b7(m_chkAutostart);
    QSignalBlocker b8(m_cmbLanguage);
    QSignalBlocker b9(m_cmbTheme);
    QSignalBlocker b10(m_chkFixCapsLock);
    QSignalBlocker b11(m_chkTypoQuotes);
    QSignalBlocker b12(m_chkEmDash);
    QSignalBlocker b13(m_chkTypoEllipsis);
    QSignalBlocker b14(m_chkAutoUpdates);

    m_chkEnabled->setChecked(m_config.enabled);
    m_chkAfterSentence->setChecked(m_config.capitalize_after_sentence);
    m_chkAfterEnter->setChecked(m_config.capitalize_after_enter);
    m_chkOnFocus->setChecked(m_config.capitalize_on_focus);
    m_chkAfterEllipsis->setChecked(m_config.capitalize_after_ellipsis);
    m_chkIgnoreUrls->setChecked(m_config.ignore_urls_and_emails);
    m_chkFixCapsLock->setChecked(m_config.fix_accidental_caps_lock);
    m_chkTypoQuotes->setChecked(m_config.typographic_quotes);
    m_chkEmDash->setChecked(m_config.em_dash);
    m_chkTypoEllipsis->setChecked(m_config.typographic_ellipsis);
    m_chkAutoUpdates->setChecked(m_config.update_auto_check);
    m_chkAutostart->setChecked(ConfigManager::isAutostartEnabled());

    int langIdx = m_cmbLanguage->findData(m_config.language);
    m_cmbLanguage->setCurrentIndex(langIdx >= 0 ? langIdx : 0);

    int themeIdx = m_cmbTheme->findData(m_config.theme);
    m_cmbTheme->setCurrentIndex(themeIdx >= 0 ? themeIdx : 0);

    m_listExclusions->clear();
    m_listExclusions->addItems(m_config.classes);
    m_editAbbrev->setText(m_config.custom_abbreviations.join(", "));

    const QString modsUpper = m_config.modifiers.toUpper();
    QSignalBlocker m1(m_modSuper), m2(m_modCtrl), m3(m_modAlt), m4(m_modShift), m5(m_editHotkeyKey);
    m_modSuper->setChecked(modsUpper.contains("SUPER") || modsUpper.contains("WIN"));
    m_modCtrl->setChecked(modsUpper.contains("CTRL"));
    m_modAlt->setChecked(modsUpper.contains("ALT"));
    m_modShift->setChecked(modsUpper.contains("SHIFT"));
    m_editHotkeyKey->setText(m_config.key);
    updateBindPreview();

    m_updatingUi = false;
}

void MainWindow::retranslateUi() {
    const QString& l = m_config.language;
    setWindowTitle(trText(l, "app_title"));
    m_titleLabel->setText("AutoCaps");
    m_subtitleLabel->setText(trText(l, "subtitle"));

    m_tabs->setTabText(0, trText(l, "tab_general"));
    m_tabs->setTabText(1, trText(l, "tab_smart_input"));
    m_tabs->setTabText(2, trText(l, "tab_exclusions"));
    m_tabs->setTabText(3, trText(l, "tab_hotkey"));
    m_tabs->setTabText(4, trText(l, "tab_updates"));

    m_grpSmartInput->setTitle(trText(l, "grp_smart_input"));
    m_chkFixCapsLock->setText(trText(l, "opt_fix_accidental_caps"));
    m_chkTypoQuotes->setText(trText(l, "opt_typographic_quotes"));
    m_chkEmDash->setText(trText(l, "opt_em_dash"));
    m_chkTypoEllipsis->setText(trText(l, "opt_typographic_ellipsis"));
    m_lblSmartInputNote->setText(trText(l, "smart_input_note"));

    m_grpUpdates->setTitle(trText(l, "grp_updates"));
    m_chkAutoUpdates->setText(trText(l, "opt_auto_update"));
    m_lblCurrentVerTitle->setText(trText(l, "lbl_current_version"));
    m_lblCurrentVerValue->setText(QString("v%1").arg(QCoreApplication::applicationVersion()));
    m_lblAvailableVerTitle->setText(trText(l, "lbl_available_version"));
    m_lblLastCheckTitle->setText(trText(l, "lbl_last_check"));
    m_lblUpdStatusTitle->setText(trText(l, "lbl_update_status"));
    m_btnCheckUpdates->setText(trText(l, "btn_check_updates"));
    m_btnDownloadUpdate->setText(trText(l, "btn_download_update"));
    m_btnSkipUpdate->setText(trText(l, "btn_skip_update"));
    m_lblUpdatesPrivacy->setText(trText(l, "updates_privacy_note"));

    m_btnStart->setText(trText(l, "btn_start"));
    m_btnRestart->setText(trText(l, "btn_restart"));

    m_grpBehavior->setTitle(trText(l, "grp_behavior"));
    m_chkEnabled->setText(trText(l, "opt_enabled"));
    m_chkAfterSentence->setText(trText(l, "opt_after_sentence"));
    m_chkAfterEnter->setText(trText(l, "opt_after_enter"));
    m_chkOnFocus->setText(trText(l, "opt_on_focus"));
    m_chkAfterEllipsis->setText(trText(l, "opt_after_ellipsis"));
    m_chkIgnoreUrls->setText(trText(l, "opt_ignore_urls"));

    m_grpSystem->setTitle(trText(l, "grp_system"));
    m_chkAutostart->setText(trText(l, "opt_autostart"));
    m_lblLanguage->setText(trText(l, "lbl_language"));
    m_lblTheme->setText(trText(l, "lbl_theme"));
    m_cmbTheme->setItemText(0, trText(l, "theme_system"));
    m_cmbTheme->setItemText(1, trText(l, "theme_light"));
    m_cmbTheme->setItemText(2, trText(l, "theme_dark"));

    m_lblCurrWinTitle->setText(trText(l, "curr_win_title"));
    m_lblExcludedClasses->setText(trText(l, "lbl_excluded_classes"));
    m_editNewClass->setPlaceholderText(trText(l, "ph_class_input"));
    m_btnAddClass->setText(trText(l, "btn_add"));
    m_btnRemoveClass->setText(trText(l, "btn_remove"));
    m_lblPresets->setText(trText(l, "lbl_presets"));
    m_btnPresetTerms->setText(trText(l, "preset_terminals"));
    m_btnPresetIdes->setText(trText(l, "preset_ides"));
    m_btnPresetPasswords->setText(trText(l, "preset_passwords"));
    m_btnPresetGames->setText(trText(l, "preset_games"));
    m_lblAbbrev->setText(trText(l, "lbl_abbrev"));
    m_editAbbrev->setPlaceholderText(trText(l, "ph_abbrev"));

    m_grpHotkey->setTitle(trText(l, "grp_hotkey"));
    m_lblModifiers->setText(trText(l, "lbl_modifiers"));
    m_lblKey->setText(trText(l, "lbl_key"));
    m_lblBindPreview->setText(trText(l, "lbl_bind_preview"));
    m_btnCopyBind->setText(trText(l, "btn_copy"));
    m_btnApplyHypr->setText(trText(l, "btn_apply_hypr"));
#ifdef Q_OS_WIN
    m_lblHyprFeedback->setText(trText(l, "win_hotkey_note"));
#endif

    m_grpSecurity->setTitle(trText(l, "grp_security"));
    m_lblSecurityNote->setText(trText(l, "security_note"));
    m_lblConfigPath->setText(
        QString("%1 %2").arg(trText(l, "lbl_config_path"), ConfigManager::configPath()));

    updateStatusUi();
}

void MainWindow::updateStatusUi() {
    const QString& l = m_config.language;

    if (!m_status.running) {
        m_statusBadge->setText(trText(l, "status_stopped"));
        m_statusBadge->setStyleSheet(
            "background-color: #64748b; color: white; padding: 4px 10px; border-radius: 10px; font-weight: 600;");
        m_serviceMetaLabel->setText(
            QString("%1: —  |  %2: —  |  %3: —")
                .arg(trText(l, "service_devices"), trText(l, "service_layout"), trText(l, "service_window")));
        m_btnStart->setVisible(true);
        m_btnRestart->setVisible(false);
        m_btnEmergency->setVisible(false);
    } else {
        m_btnStart->setVisible(false);
        m_btnRestart->setVisible(true);
        m_btnEmergency->setVisible(true);

        if (m_status.emergency_paused) {
            m_statusBadge->setText(trText(l, "status_running_emergency"));
            m_statusBadge->setStyleSheet(
                "background-color: #dc2626; color: white; padding: 4px 10px; border-radius: 10px; font-weight: 600;");
            m_btnEmergency->setText(trText(l, "btn_resume_grab"));
        } else if (!m_status.grab_active) {
            m_statusBadge->setText(trText(l, "status_no_keyboards"));
            m_statusBadge->setStyleSheet(
                "background-color: #d97706; color: white; padding: 4px 10px; border-radius: 10px; font-weight: 600;");
            m_btnEmergency->setText(trText(l, "btn_emergency"));
        } else if (!m_status.enabled) {
            m_statusBadge->setText(trText(l, "status_running_disabled"));
            m_statusBadge->setStyleSheet(
                "background-color: #64748b; color: white; padding: 4px 10px; border-radius: 10px; font-weight: 600;");
            m_btnEmergency->setText(trText(l, "btn_emergency"));
        } else if (m_status.active_window_excluded) {
            m_statusBadge->setText(trText(l, "status_running_excluded"));
            m_statusBadge->setStyleSheet(
                "background-color: #d97706; color: white; padding: 4px 10px; border-radius: 10px; font-weight: 600;");
            m_btnEmergency->setText(trText(l, "btn_emergency"));
        } else {
            m_statusBadge->setText(trText(l, "status_running_active"));
            m_statusBadge->setStyleSheet(
                "background-color: #16a34a; color: white; padding: 4px 10px; border-radius: 10px; font-weight: 600;");
            m_btnEmergency->setText(trText(l, "btn_emergency"));
        }

        const QString win = m_status.active_window_class.isEmpty()
            ? QStringLiteral("—")
            : m_status.active_window_class;
        const QString lay = m_status.active_layout_name.isEmpty()
            ? QStringLiteral("—")
            : m_status.active_layout_name;
        const QString hypr = m_status.hyprland_connected
            ? trText(l, "connected")
            : trText(l, "disconnected");

        m_serviceMetaLabel->setText(
            QString("%1: %2  |  %3: %4  |  %5: %6  |  %7: %8")
                .arg(trText(l, "service_devices"))
                .arg(m_status.grabbed_devices.size())
                .arg(trText(l, "service_layout"), lay)
                .arg(trText(l, "service_window"), win)
                .arg(trText(l, "service_hyprland"), hypr));
    }

    if (!m_status.last_error.isEmpty()) {
        m_errorLabel->setText(m_status.last_error);
        m_errorLabel->setVisible(true);
    } else {
        m_errorLabel->setVisible(false);
    }

    const bool hasWin = !m_status.active_window_class.isEmpty();
    m_lblCurrWinClass->setText(hasWin ? m_status.active_window_class : trText(l, "curr_win_none"));
    m_btnToggleCurrWin->setEnabled(hasWin && m_status.running);
    m_btnToggleCurrWin->setText(
        m_status.active_window_excluded ? trText(l, "btn_include_curr") : trText(l, "btn_exclude_curr"));

    updateUpdatesTabUi();
}

void MainWindow::onStatusUpdated(const DaemonStatusDto& status) {
    m_status = status;
    // Sync toggles changed externally (e.g. from Waybar tray or CLI) without feedback loop
    if (status.running) {
        m_updatingUi = true;
        {
            QSignalBlocker b1(m_chkEnabled);
            QSignalBlocker b2(m_chkAfterEnter);
            QSignalBlocker b3(m_chkFixCapsLock);
            QSignalBlocker b4(m_chkTypoQuotes);
            QSignalBlocker b5(m_chkEmDash);
            QSignalBlocker b6(m_chkTypoEllipsis);
            QSignalBlocker b7(m_chkAutoUpdates);
            m_chkEnabled->setChecked(status.enabled);
            m_chkAfterEnter->setChecked(status.capitalize_after_enter);
            m_chkFixCapsLock->setChecked(status.fix_accidental_caps_lock);
            m_chkTypoQuotes->setChecked(status.typographic_quotes);
            m_chkEmDash->setChecked(status.em_dash);
            m_chkTypoEllipsis->setChecked(status.typographic_ellipsis);
            m_chkAutoUpdates->setChecked(status.update_auto_check);
        }
        m_config.enabled = status.enabled;
        m_config.capitalize_after_enter = status.capitalize_after_enter;
        m_config.fix_accidental_caps_lock = status.fix_accidental_caps_lock;
        m_config.typographic_quotes = status.typographic_quotes;
        m_config.em_dash = status.em_dash;
        m_config.typographic_ellipsis = status.typographic_ellipsis;
        m_config.update_auto_check = status.update_auto_check;
        m_config.skipped_version = status.skipped_version;
        if (status.last_update_check_unix > 0) {
            m_config.last_check_timestamp = status.last_update_check_unix;
        }
        if (!status.latest_version.isEmpty()) {
            m_config.last_known_version = status.latest_version;
        }

        // Reload exclusions list in case tray toggled current app
        const GuiConfig diskCfg = ConfigManager::loadOrCreateDefault();
        if (diskCfg.classes != m_config.classes) {
            m_config.classes = diskCfg.classes;
            m_listExclusions->clear();
            m_listExclusions->addItems(m_config.classes);
        }
        m_updatingUi = false;
    }
    updateStatusUi();
}

void MainWindow::saveAndNotifyDaemon() {
    if (m_updatingUi) {
        return;
    }
    m_config.enabled = m_chkEnabled->isChecked();
    m_config.capitalize_after_sentence = m_chkAfterSentence->isChecked();
    m_config.capitalize_after_enter = m_chkAfterEnter->isChecked();
    m_config.capitalize_on_focus = m_chkOnFocus->isChecked();
    m_config.capitalize_after_ellipsis = m_chkAfterEllipsis->isChecked();
    m_config.ignore_urls_and_emails = m_chkIgnoreUrls->isChecked();
    m_config.ignore_numbers = m_chkIgnoreUrls->isChecked();
    m_config.fix_accidental_caps_lock = m_chkFixCapsLock->isChecked();
    m_config.typographic_quotes = m_chkTypoQuotes->isChecked();
    m_config.em_dash = m_chkEmDash->isChecked();
    m_config.typographic_ellipsis = m_chkTypoEllipsis->isChecked();
    m_config.update_auto_check = m_chkAutoUpdates->isChecked();

    m_config.classes.clear();
    for (int i = 0; i < m_listExclusions->count(); ++i) {
        const QString item = m_listExclusions->item(i)->text().trimmed();
        if (!item.isEmpty()) {
            m_config.classes.append(item);
        }
    }

    m_config.custom_abbreviations.clear();
    for (const QString& part : m_editAbbrev->text().split(',', Qt::SkipEmptyParts)) {
        const QString trimmed = part.trimmed();
        if (!trimmed.isEmpty()) {
            m_config.custom_abbreviations.append(trimmed);
        }
    }

    ConfigManager::save(m_config);
    m_dbus->reloadConfig();
}

void MainWindow::onLanguageChanged(int) {
    if (m_updatingUi) return;
    m_config.language = m_cmbLanguage->currentData().toString();
    ConfigManager::save(m_config);
    m_dbus->reloadConfig();
    retranslateUi();
}

void MainWindow::onThemeChanged(int) {
    if (m_updatingUi) return;
    m_config.theme = m_cmbTheme->currentData().toString();
    applyTheme(*qApp, m_config.theme);
    ConfigManager::save(m_config);
}

void MainWindow::onAutostartToggled(bool checked) {
    if (m_updatingUi) return;
    if (!ConfigManager::setAutostartEnabled(checked)) {
        QSignalBlocker b(m_chkAutostart);
        m_chkAutostart->setChecked(ConfigManager::isAutostartEnabled());
    }
}

void MainWindow::onAddExclusion() {
    const QString text = m_editNewClass->text().trimmed();
    if (text.isEmpty()) return;
    for (int i = 0; i < m_listExclusions->count(); ++i) {
        if (m_listExclusions->item(i)->text().compare(text, Qt::CaseInsensitive) == 0) {
            m_editNewClass->clear();
            return;
        }
    }
    m_listExclusions->addItem(text);
    m_editNewClass->clear();
    saveAndNotifyDaemon();
}

void MainWindow::onRemoveExclusion() {
    const auto selected = m_listExclusions->selectedItems();
    if (selected.isEmpty()) return;
    for (QListWidgetItem* item : selected) {
        delete m_listExclusions->takeItem(m_listExclusions->row(item));
    }
    saveAndNotifyDaemon();
}

void MainWindow::onToggleCurrentApp() {
    m_dbus->toggleCurrentAppExclusion();
}

void MainWindow::onAddPreset(const QStringList& classes) {
    for (const QString& cls : classes) {
        bool exists = false;
        for (int i = 0; i < m_listExclusions->count(); ++i) {
            if (m_listExclusions->item(i)->text().compare(cls, Qt::CaseInsensitive) == 0) {
                exists = true;
                break;
            }
        }
        if (!exists) {
            m_listExclusions->addItem(cls);
        }
    }
    saveAndNotifyDaemon();
}

void MainWindow::onHotkeyChanged() {
    if (m_updatingUi) return;
    QStringList mods;
#ifdef Q_OS_WIN
    if (m_modSuper->isChecked()) mods << "WIN";
#else
    if (m_modSuper->isChecked()) mods << "SUPER";
#endif
    if (m_modCtrl->isChecked()) mods << "CTRL";
    if (m_modAlt->isChecked()) mods << "ALT";
    if (m_modShift->isChecked()) mods << "SHIFT";
    m_config.modifiers = mods.join(' ');
    m_config.key = m_editHotkeyKey->text().trimmed().toUpper();
    if (m_config.key.isEmpty()) {
        m_config.key = "C";
    }
    updateBindPreview();
    ConfigManager::save(m_config);
#ifdef Q_OS_WIN
    m_dbus->reloadConfig();
#endif
}

void MainWindow::updateBindPreview() {
#ifdef Q_OS_WIN
    const QString m = m_config.modifiers.trimmed();
    const QString k = m_config.key.trimmed().isEmpty() ? QStringLiteral("C") : m_config.key.trimmed();
    QStringList parts = m.split(' ', Qt::SkipEmptyParts);
    parts << k;
    m_editBindPreview->setText(parts.join(" + "));
#else
    m_editBindPreview->setText(m_config.hyprlandBindLine());
#endif
}

void MainWindow::onCopyBind() {
    QGuiApplication::clipboard()->setText(m_editBindPreview->text());
    m_lblHyprFeedback->setText(trText(m_config.language, "copied"));
    QTimer::singleShot(2000, this, [this]() { m_lblHyprFeedback->clear(); });
}

void MainWindow::onSaveHyprlandConf() {
    bool alreadySourced = false;
    if (ConfigManager::saveHyprlandBindSnippet(m_config, &alreadySourced)) {
        m_lblHyprFeedback->setText(
            alreadySourced ? trText(m_config.language, "hypr_already_sourced")
                           : trText(m_config.language, "hypr_saved_msg"));
    }
}

void MainWindow::updateUpdatesTabUi() {
    const QString& l = m_config.language;
    const quint64 lastTs = m_status.last_update_check_unix > 0
        ? m_status.last_update_check_unix
        : m_config.last_check_timestamp;

    if (lastTs == 0) {
        m_lblLastCheckValue->setText(trText(l, "last_check_never"));
    } else {
        const QDateTime dt = QDateTime::fromSecsSinceEpoch(static_cast<qint64>(lastTs)).toLocalTime();
        m_lblLastCheckValue->setText(dt.toString("yyyy-MM-dd HH:mm"));
    }

    const QString knownAvail = !m_status.latest_version.isEmpty()
        ? m_status.latest_version
        : m_config.last_known_version;
    if (knownAvail.isEmpty()) {
        m_lblAvailableVerValue->setText(trText(l, "available_version_none"));
        m_lblAvailableVerValue->setStyleSheet("");
    } else if (m_status.update_available) {
        m_lblAvailableVerValue->setText(QString("v%1").arg(knownAvail));
        m_lblAvailableVerValue->setStyleSheet("color: #16a34a; font-weight: 600;");
    } else {
        m_lblAvailableVerValue->setText(trText(l, "available_version_up_to_date").arg(knownAvail));
        m_lblAvailableVerValue->setStyleSheet("font-weight: 600;");
    }

    const bool checking = m_guiCheckingUpdates
        || (m_status.running && m_status.update_check_status == "checking");
    const bool busy = checking || m_installingUpdate;
    m_btnCheckUpdates->setEnabled(!busy);

    if (m_installingUpdate) {
        m_updProgressBar->setVisible(true);
        if (m_installProgressPct > 0) {
            m_updProgressBar->setRange(0, 100);
            m_updProgressBar->setValue(m_installProgressPct);
        } else {
            m_updProgressBar->setRange(0, 0);
        }
        m_lblUpdStatusValue->setText(
            m_installStageText.isEmpty() ? trText(l, "upd_stage_preparing") : m_installStageText);
        m_lblUpdStatusValue->setStyleSheet("font-weight: 600;");
    } else if (checking) {
        m_updProgressBar->setVisible(true);
        m_updProgressBar->setRange(0, 0);
        m_lblUpdStatusValue->setText(trText(l, "upd_status_checking"));
        m_lblUpdStatusValue->setStyleSheet("");
    } else {
        m_updProgressBar->setVisible(false);
        const QString effectiveStatus = !m_status.update_check_status.isEmpty()
            ? m_status.update_check_status
            : (m_config.update_auto_check ? QStringLiteral("") : QStringLiteral("disabled"));

        if (effectiveStatus == "update_available" && !knownAvail.isEmpty()) {
            m_lblUpdStatusValue->setText(trText(l, "upd_status_available").arg(knownAvail));
            m_lblUpdStatusValue->setStyleSheet("color: #16a34a; font-weight: 600;");
        } else if (effectiveStatus == "skipped" && !knownAvail.isEmpty()) {
            m_lblUpdStatusValue->setText(trText(l, "upd_status_skipped").arg(knownAvail));
            m_lblUpdStatusValue->setStyleSheet("");
        } else if (effectiveStatus == "up_to_date") {
            m_lblUpdStatusValue->setText(trText(l, "upd_status_up_to_date"));
            m_lblUpdStatusValue->setStyleSheet("");
        } else if (effectiveStatus == "disabled") {
            m_lblUpdStatusValue->setText(trText(l, "upd_status_disabled"));
            m_lblUpdStatusValue->setStyleSheet("");
        } else if (effectiveStatus == "error") {
            m_lblUpdStatusValue->setText(trText(l, "upd_status_error").arg(m_status.update_check_error));
            m_lblUpdStatusValue->setStyleSheet("color: #ef4444;");
        } else {
            m_lblUpdStatusValue->setText(trText(l, "upd_status_unknown"));
            m_lblUpdStatusValue->setStyleSheet("");
        }
    }

    const bool hasAvailable = m_status.update_available && !knownAvail.isEmpty();
    m_btnDownloadUpdate->setVisible(hasAvailable);
    m_btnDownloadUpdate->setEnabled(hasAvailable && !busy);
    m_btnSkipUpdate->setVisible(hasAvailable && !m_status.update_skipped);
    m_btnSkipUpdate->setEnabled(!busy);

    const QString skipped = !m_status.skipped_version.isEmpty()
        ? m_status.skipped_version
        : m_config.skipped_version;
    m_btnClearSkip->setVisible(!skipped.isEmpty());
    m_btnClearSkip->setEnabled(!busy);
    if (!skipped.isEmpty()) {
        m_btnClearSkip->setText(trText(l, "btn_clear_skip").arg(skipped));
    }
}

QString MainWindow::resolveAutocapsCliPath() const {
    const QString siblingName =
#ifdef Q_OS_WIN
        QStringLiteral("autocaps.exe");
#else
        QStringLiteral("autocaps");
#endif
    const QString sibling = QCoreApplication::applicationDirPath() + "/" + siblingName;
    if (QFileInfo::exists(sibling) && QFileInfo(sibling).isExecutable()) {
        return sibling;
    }
#ifndef Q_OS_WIN
    if (QFileInfo::exists("/usr/bin/autocaps") && QFileInfo("/usr/bin/autocaps").isExecutable()) {
        return QStringLiteral("/usr/bin/autocaps");
    }
#endif
    return QStandardPaths::findExecutable(siblingName);
}

void MainWindow::applyProgressStage(int pct, const QString& stage) {
    const QString& l = m_config.language;
    m_installProgressPct = pct;
    if (stage == "checking") {
        m_installStageText = trText(l, "upd_stage_checking");
    } else if (stage == "downloading") {
        m_installStageText = trText(l, "upd_stage_downloading").arg(pct);
    } else if (stage == "verifying") {
        m_installStageText = trText(l, "upd_stage_verifying");
    } else if (stage == "stopping_service") {
        m_installStageText = trText(l, "upd_stage_stopping_service");
    } else if (stage == "authenticating") {
        m_installStageText = trText(l, "upd_stage_authenticating");
    } else if (stage == "installing" || stage == "migrating") {
        m_installStageText = trText(l, "upd_stage_installing");
    } else if (stage == "restarting_service") {
        m_installStageText = trText(l, "upd_stage_restarting_service");
    } else if (stage == "launching_setup") {
        m_installStageText = trText(l, "upd_stage_launching_setup");
    } else if (stage == "done") {
        m_installStageText = trText(l, "upd_stage_done");
    } else {
        m_installStageText = trText(l, "upd_stage_preparing");
    }
    updateUpdatesTabUi();
}

void MainWindow::onCheckUpdatesClicked() {
    if (m_guiCheckingUpdates || m_installingUpdate) return;
    checkUpdatesViaCli(true);
}

void MainWindow::onDownloadUpdateClicked() {
    if (m_installingUpdate || m_guiCheckingUpdates) return;
    const QString targetVer = !m_status.latest_version.isEmpty()
        ? m_status.latest_version
        : m_config.last_known_version;
    if (!m_status.update_available || targetVer.isEmpty()) return;

    const QString& l = m_config.language;
    const QString confirmMsg =
#ifdef Q_OS_WIN
        trText(l, "upd_confirm_windows").arg(targetVer);
#else
        trText(l, "upd_confirm_linux").arg(targetVer);
#endif
    const auto reply = QMessageBox::question(
        this,
        trText(l, "upd_confirm_title"),
        confirmMsg,
        QMessageBox::Yes | QMessageBox::No,
        QMessageBox::Yes);
    if (reply != QMessageBox::Yes) {
        return;
    }

    const QString cliBin = resolveAutocapsCliPath();
    if (cliBin.isEmpty()) {
        m_status.update_check_status = QStringLiteral("error");
        m_status.update_check_error = QStringLiteral("autocaps CLI not found");
        updateUpdatesTabUi();
        return;
    }

    if (m_installProc) {
        m_installProc->deleteLater();
        m_installProc = nullptr;
    }

    m_installingUpdate = true;
    m_installProgressPct = 5;
    m_installStageText = trText(l, "upd_stage_preparing");
    updateUpdatesTabUi();

    m_installProc = new QProcess(this);
    auto* stdoutBuf = new QByteArray();
    auto* lastErrLine = new QString();

    connect(m_installProc, &QProcess::readyReadStandardOutput, this, [this, stdoutBuf]() {
        if (!m_installProc) return;
        stdoutBuf->append(m_installProc->readAllStandardOutput());
        int nl = -1;
        while ((nl = stdoutBuf->indexOf('\n')) >= 0) {
            const QString line = QString::fromUtf8(stdoutBuf->left(nl)).trimmed();
            stdoutBuf->remove(0, nl + 1);
            if (line.startsWith("PROGRESS:")) {
                const QStringList parts = line.split(':');
                if (parts.size() >= 3) {
                    bool ok = false;
                    const int pct = parts[1].toInt(&ok);
                    if (ok) {
                        applyProgressStage(pct, parts[2]);
                    }
                }
            }
        }
    });

    connect(m_installProc, &QProcess::readyReadStandardError, this, [this, lastErrLine]() {
        if (!m_installProc) return;
        const QString errOut = QString::fromUtf8(m_installProc->readAllStandardError());
        const QStringList lines = errOut.split('\n', Qt::SkipEmptyParts);
        if (!lines.isEmpty()) {
            *lastErrLine = lines.last().trimmed();
        }
    });

    connect(m_installProc, &QProcess::finished, this,
            [this, stdoutBuf, lastErrLine](int exitCode, QProcess::ExitStatus exitStatus) {
                const QString errMsg = *lastErrLine;
                delete stdoutBuf;
                delete lastErrLine;
                if (m_installProc) {
                    m_installProc->deleteLater();
                    m_installProc = nullptr;
                }

                if (exitStatus == QProcess::NormalExit && exitCode == 0) {
                    m_installingUpdate = false;
                    m_installProgressPct = 100;
#ifndef Q_OS_WIN
                    m_installStageText = trText(m_config.language, "upd_stage_done");
                    m_status.update_check_status = QStringLiteral("up_to_date");
                    m_status.update_available = false;
                    updateUpdatesTabUi();

                    const QString relaunchBin = QFileInfo::exists("/usr/bin/autocaps-gui")
                        ? QStringLiteral("/usr/bin/autocaps-gui")
                        : QCoreApplication::applicationFilePath();
                    QTimer::singleShot(350, qApp, [relaunchBin]() {
                        QProcess::startDetached(relaunchBin, {});
                        qApp->quit();
                    });
#else
                    m_installStageText = trText(m_config.language, "upd_stage_launching_setup");
                    updateUpdatesTabUi();
#endif
                } else {
                    m_installingUpdate = false;
                    m_installProgressPct = 0;
                    m_installStageText.clear();
                    m_status.update_check_status = QStringLiteral("error");
                    m_status.update_check_error = errMsg.isEmpty()
                        ? QString("Update failed (exit code %1)").arg(exitCode)
                        : errMsg;
                    updateUpdatesTabUi();
                }
            });

    m_installProc->start(
        cliBin,
        {"update", "--gui", "--yes", "--lang", l == "ru" ? QStringLiteral("ru") : QStringLiteral("en")});
}

void MainWindow::onSkipUpdateClicked() {
    if (m_status.latest_version.isEmpty()) return;
    if (m_status.running) {
        m_dbus->skipUpdateVersion(m_status.latest_version);
    } else {
        m_config.skipped_version = m_status.latest_version;
        m_status.skipped_version = m_status.latest_version;
        m_status.update_skipped = true;
        m_status.update_check_status = QStringLiteral("skipped");
        ConfigManager::save(m_config);
        updateUpdatesTabUi();
    }
}

void MainWindow::onClearSkippedClicked() {
    if (m_status.running) {
        m_dbus->skipUpdateVersion(QString());
    } else {
        m_config.skipped_version.clear();
        m_status.skipped_version.clear();
        m_status.update_skipped = false;
        if (m_status.update_available) {
            m_status.update_check_status = QStringLiteral("update_available");
        }
        ConfigManager::save(m_config);
        updateUpdatesTabUi();
    }
}

void MainWindow::checkUpdatesViaCli(bool force) {
    if (m_guiCheckingUpdates || m_installingUpdate) return;
    const QString cliBin = resolveAutocapsCliPath();
    if (cliBin.isEmpty()) {
        if (m_status.running) {
            m_dbus->checkUpdates();
            m_status.update_check_status = QStringLiteral("checking");
            updateUpdatesTabUi();
        } else {
            m_status.update_check_status = QStringLiteral("error");
            m_status.update_check_error = QStringLiteral("autocaps CLI not found");
            updateUpdatesTabUi();
        }
        return;
    }

    if (m_checkProc) {
        m_checkProc->deleteLater();
        m_checkProc = nullptr;
    }

    m_guiCheckingUpdates = true;
    m_status.update_check_status = QStringLiteral("checking");
    m_status.update_check_error.clear();
    updateUpdatesTabUi();

    m_checkProc = new QProcess(this);
    connect(m_checkProc, &QProcess::finished, this,
            [this](int exitCode, QProcess::ExitStatus exitStatus) {
                const QByteArray rawOut = m_checkProc ? m_checkProc->readAllStandardOutput() : QByteArray();
                const QByteArray rawErr = m_checkProc ? m_checkProc->readAllStandardError() : QByteArray();
                if (m_checkProc) {
                    m_checkProc->deleteLater();
                    m_checkProc = nullptr;
                }
                m_guiCheckingUpdates = false;

                const QJsonDocument doc = QJsonDocument::fromJson(rawOut);
                const QJsonObject obj = doc.object();
                if (exitStatus == QProcess::NormalExit && exitCode == 0 && obj.contains("result")) {
                    const QJsonObject res = obj.value("result").toObject();
                    const quint64 ts = static_cast<quint64>(obj.value("checked_at_unix").toInteger(
                        QDateTime::currentSecsSinceEpoch()));
                    const QString latest = res.value("latest_version").toString();
                    const bool avail = res.value("update_available").toBool(false);
                    const bool skipped = res.value("skipped").toBool(false);

                    m_config.last_check_timestamp = ts;
                    m_status.last_update_check_unix = ts;
                    m_status.update_available = avail;
                    m_status.update_skipped = skipped;
                    m_status.latest_version = latest;
                    m_status.update_release_url = res.value("release_url").toString();
                    m_status.update_check_error.clear();
                    m_status.update_check_status = avail
                        ? (skipped ? QStringLiteral("skipped") : QStringLiteral("update_available"))
                        : QStringLiteral("up_to_date");
                    if (!latest.isEmpty()) {
                        m_config.last_known_version = latest;
                    }
                    ConfigManager::save(m_config);
                    updateUpdatesTabUi();

                    // Also sync daemon tray/state from the newly updated cache if daemon is running.
                    if (m_status.running) {
                        m_dbus->checkUpdates();
                    }
                } else {
                    const QString errText = !obj.value("error").toString().isEmpty()
                        ? obj.value("error").toString()
                        : QString::fromUtf8(rawErr).trimmed();
                    m_status.update_check_status = QStringLiteral("error");
                    m_status.update_check_error = errText.isEmpty()
                        ? QString("Update check failed (%1)").arg(exitCode)
                        : errText;
                    updateUpdatesTabUi();
                }
            });

    QStringList args{"update", "--check", "--json"};
    if (force) {
        args << "--force";
    }
    m_checkProc->start(cliBin, args);
}

}  // namespace autocaps
