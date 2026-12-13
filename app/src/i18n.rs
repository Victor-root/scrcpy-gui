//! Every text of the interface, English first and French second. Texts stay formal in every language.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Fr,
}

macro_rules! strings {
    ($($k:ident: $en:expr, $fr:expr;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum S { $($k),* }
        impl S {
            pub fn text(self, lang: Lang) -> &'static str {
                match (self, lang) {
                    $((S::$k, Lang::En) => $en, (S::$k, Lang::Fr) => $fr,)*
                }
            }
        }
    };
}

strings! {
    Activity: "Console", "Console";
    Run: "Run", "Exécuter";
    TermPh: "adb command", "Commande adb";
    CopyLog: "Copy log", "Copier le journal";
    SaveReport: "Save report", "Enregistrer le rapport";
    ClearLog: "Clear log", "Effacer le journal";
    OpenConsole: "Open in a window", "Ouvrir dans une fenêtre";
    ThemeLight: "Light theme", "Thème clair";
    ThemeDark: "Dark theme", "Thème sombre";
    ThemeAuto: "Follow the system", "Suivre le système";
    Accent: "Accent color", "Couleur d'accentuation";
    Settings: "Settings", "Paramètres";
    Devices: "Devices", "Appareils";
    Refresh: "Refresh devices", "Actualiser les appareils";
    OnNetwork: "On the network", "Sur le réseau";
    Connect: "Connect", "Connecter";
    Pair: "Pair", "Associer";
    AddWifi: "Connect over Wi-Fi", "Connecter en Wi-Fi";
    NoDevices: "No device detected", "Aucun appareil détecté";
    NoDevicesHint: "Plug in a device with USB debugging enabled, or connect over Wi-Fi.", "Branchez un appareil dont le débogage USB est activé, ou connectez-le en Wi-Fi.";
    Usb: "USB", "USB";
    Wifi: "Wi-Fi", "Wi-Fi";
    Live: "Live", "Actif";
    Shared: "Internet shared", "Internet partagé";
    ReadyConnect: "Ready to connect", "Prêt à se connecter";
    WaitPair: "Waiting for pairing", "En attente d'association";
    Scrcpy: "scrcpy", "scrcpy";
    Gnirehtet: "Gnirehtet", "Gnirehtet";
    Installed: "Installed", "Installé";
    Missing: "Not installed", "Non installé";
    UpToDate: "Up to date", "À jour";
    UpdateTo: "Update to {v}", "Mettre à jour vers {v}";
    Download: "Download", "Télécharger";
    Downloading: "Downloading", "Téléchargement";
    NoSelected: "No device selected", "Aucun appareil sélectionné";
    NoSelectedHint: "Select a device in the list to start a session", "Sélectionnez un appareil dans la liste pour démarrer une session";
    Mirror: "Mirror", "Miroir";
    Camera: "Camera", "Caméra";
    Desktop: "Desktop", "Bureau";
    StartMirror: "Start mirror", "Démarrer le miroir";
    StartCamera: "Start camera", "Démarrer la caméra";
    StartDesktop: "Start desktop", "Démarrer le bureau";
    StopMirror: "Stop mirror", "Arrêter le miroir";
    StopCamera: "Stop camera", "Arrêter la caméra";
    StopDesktop: "Stop desktop", "Arrêter le bureau";
    Restart: "Restart to apply", "Redémarrer pour appliquer";
    ChangesPending: "Changes apply at the next start", "Les modifications s'appliquent au prochain démarrage";
    Mirroring: "Mirroring", "Miroir actif";
    CameraLive: "Camera live", "Caméra active";
    DesktopLive: "Desktop live", "Bureau actif";
    Ready: "Ready", "Prêt";
    QaShot: "Copy mirror screenshot", "Copier une capture du miroir";
    QaCenter: "Recenter window", "Recentrer la fenêtre";
    QaDrag: "Move borderless window", "Déplacer la fenêtre sans bordure";
    QaPush: "Send a file to Downloads", "Envoyer un fichier vers Téléchargements";
    QaInstall: "Install an APK", "Installer un APK";
    Video: "Video", "Vidéo";
    Codec: "Codec", "Codec";
    Bitrate: "Bitrate", "Débit";
    Fps: "Frame rate", "Fréquence d'images";
    Auto: "Automatic", "Automatique";
    Renderer: "Renderer", "Rendu";
    Vsync: "VSync (anti-tearing)", "VSync (anti-déchirement)";
    Audio: "Audio", "Audio";
    FwdAudio: "Forward device audio", "Transmettre l'audio de l'appareil";
    AudioCodec: "Audio codec", "Codec audio";
    Recording: "Recording", "Enregistrement";
    Record: "Record the session", "Enregistrer la session";
    Folder: "Folder", "Dossier";
    RecHint: "File name: scrcpy_device_date.mkv", "Nom du fichier : scrcpy_appareil_date.mkv";
    Browse: "Browse", "Parcourir";
    Window: "Window", "Fenêtre";
    OnTop: "Always on top", "Toujours au premier plan";
    Fullscreen: "Full screen", "Plein écran";
    Borderless: "Borderless window", "Fenêtre sans bordure";
    RememberPos: "Remember position", "Mémoriser la position";
    Background: "Background", "Fond";
    Shortcuts: "Global shortcuts", "Raccourcis globaux";
    ScShot: "Capture", "Capture";
    ScCenter: "Recenter", "Recentrer";
    ScDrag: "Move", "Glisser";
    ShTitle: "Shortcuts", "Raccourcis";
    ShGlobal: "Global", "Globaux";
    ShWindow: "In the mirror window", "Dans la fenêtre du miroir";
    Or: "or", "ou";
    SkFull: "Full screen", "Plein écran";
    SkHome: "Home", "Accueil";
    SkBack: "Back", "Retour";
    SkRecents: "Recent apps", "Apps récentes";
    SkPower: "Power", "Alimentation";
    SkRotate: "Rotate", "Rotation";
    SkPaste: "Paste", "Coller";
    SkOff: "Screen off", "Écran éteint";
    Control: "Control", "Contrôle";
    StayAwake: "Stay awake", "Rester éveillé";
    TurnOff: "Screen off", "Écran éteint";
    KeepActive: "Stay active", "Rester actif";
    Clip: "Clipboard", "Presse-papiers";
    NoHover: "Ignore hover", "Ignorer le survol";
    HidKb: "Keyboard HID", "Clavier HID";
    HidMouse: "Mouse HID", "Souris HID";
    Otg: "OTG only", "OTG seul";
    NotForCamera: "Not available in camera mode", "Indisponible en mode caméra";
    Display: "Display", "Affichage";
    MaxSize: "Max size", "Taille maximale";
    Original: "Original", "Originale";
    Rotation: "Rotation", "Rotation";
    RotDefault: "Default", "Par défaut";
    RotMirror: "Mirrored", "Inversée";
    Cam: "Camera", "Caméra";
    Facing: "Facing", "Orientation";
    Back: "Back", "Arrière";
    Front: "Front", "Avant";
    External: "Ext.", "Ext.";
    CameraSel: "Camera", "Caméra";
    Size: "Size", "Taille";
    Aspect: "Aspect", "Format";
    Sensor: "Sensor", "Capteur";
    HighSpeed: "High speed", "Haute vitesse";
    Torch: "Torch", "Lampe";
    Zoom: "Zoom", "Zoom";
    ListCameras: "Read cameras from the device", "Lire les caméras de l'appareil";
    Vdisplay: "Virtual display", "Affichage virtuel";
    Width: "Width", "Largeur";
    Height: "Height", "Hauteur";
    Density: "Density", "Densité";
    Flex: "Resize with the window", "Adapter à la fenêtre";
    VdHint: "Opens a separate desktop on the device.", "Ouvre un bureau distinct sur l'appareil.";
    Net: "Internet sharing", "Partage Internet";
    NetDesc: "Shares this computer's connection with the device through Gnirehtet.", "Partage la connexion de l'ordinateur via Gnirehtet.";
    ShareOn: "Share the connection", "Partager la connexion";
    Relay: "Relay", "Relais";
    RelayRunning: "Running", "En cours";
    RelayStopped: "Stopped", "Arrêté";
    Sharing: "Devices sharing", "Appareils en partage";
    NetNeed: "Gnirehtet required", "Gnirehtet requis";
    SettingsTitle: "Settings", "Paramètres";
    SettingsSub: "Tools, language and connection", "Outils, langue et connexion";
    Tools: "Tools", "Outils";
    ScrcpyPath: "Folder for scrcpy and adb", "Dossier de scrcpy et adb";
    PathPh: "Default: scrcpy-bin next to the application", "Par défaut : scrcpy-bin à côté de l'application";
    CheckUpdate: "Check for updates", "Rechercher des mises à jour";
    Language: "Language", "Langue";
    Adb: "Connection", "Connexion";
    KillAdb: "Restart the adb server", "Redémarrer le serveur adb";
    ClearRecents: "Forget recent connections", "Oublier les connexions récentes";
    Close: "Close", "Fermer";
    Done: "Done", "Terminé";
    WifiTitle: "Connect over Wi-Fi", "Connexion en Wi-Fi";
    WifiSub: "Wireless debugging", "Débogage sans fil";
    TabConnect: "Connect", "Connecter";
    TabPair: "Pair", "Associer";
    Address: "Address and port", "Adresse et port";
    Code: "Pairing code", "Code d'association";
    Recent: "Recent connections", "Connexions récentes";
    PairHint: "On the device, open Developer options, then Wireless debugging, then Pair device with pairing code.", "Sur l'appareil, ouvrez Options pour les développeurs, puis Débogage sans fil, puis Associer l'appareil avec un code d'association.";
    Connecting: "Connecting", "Connexion en cours";
    ConnectedTo: "Connected to {a}", "Connecté à {a}";
    FailedTo: "Could not connect to {a}", "Connexion impossible à {a}";
    StalePort: "The port may have changed since the last connection. Open Wireless debugging on the device and read the current address.", "Le port a peut-être changé depuis la dernière connexion. Ouvrez Débogage sans fil sur l'appareil et relevez l'adresse actuelle.";
    Paired: "Paired with {a}", "Association réussie avec {a}";
    PairFail: "Pairing failed. The code may be wrong or expired.", "Échec de l'association. Le code est peut-être incorrect ou expiré.";
    AccentTitle: "Accent color", "Couleur d'accentuation";
    AccentSub: "Applied everywhere, in both themes", "Appliquée partout, dans les deux thèmes";
    Custom: "Custom", "Personnalisée";
    Hex: "Hex value", "Valeur hexadécimale";
    Reset: "Reset", "Réinitialiser";
    TShot: "Screenshot copied to the clipboard", "Capture copiée dans le presse-papiers";
    TSent: "File sent to Downloads", "Fichier envoyé vers Téléchargements";
    TInstalled: "APK installed", "APK installé";
    TNoRun: "Start a session first", "Démarrez d'abord une session";
    TDrag: "Move the window with the mouse, click to drop it", "Déplacez la fenêtre à la souris, cliquez pour la déposer";
    TCleared: "Log cleared", "Journal effacé";
    TCopied: "Log copied", "Journal copié";
    TSaved: "Report saved", "Rapport enregistré";
    TStarted: "Session started", "Session démarrée";
    TStopped: "Session stopped", "Session arrêtée";
    TAdb: "adb server restarted", "Serveur adb redémarré";
    TRecents: "Recent connections cleared", "Connexions récentes effacées";
    TEnabled: "Internet sharing enabled", "Partage Internet activé";
    TDisabled: "Internet sharing disabled", "Partage Internet désactivé";
    TInstalledScrcpy: "scrcpy installed", "scrcpy installé";
    Demo: "Mock-up states", "États de la maquette";
    DNormal: "Normal", "Normal";
    DEmpty: "No device", "Aucun appareil";
    DMissing: "scrcpy missing", "scrcpy absent";
    DDl: "Downloading", "Téléchargement";
    DRun: "Session running", "Session active";
}
