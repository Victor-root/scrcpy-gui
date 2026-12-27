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
            #[cfg(test)]
            pub const ALL: &'static [S] = &[$(S::$k),*];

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
    Browse: "Browse", "Parcourir";
    Window: "Window", "Fenêtre";
    OnTop: "Always on top", "Toujours au premier plan";
    Fullscreen: "Full screen", "Plein écran";
    Borderless: "Borderless window", "Fenêtre sans bordure";
    RememberPos: "Remember position", "Mémoriser la position";
    Background: "Background", "Fond";
    ScShot: "Capture", "Capture";
    ScCenter: "Recenter", "Recentrer";
    ScDrag: "Move", "Glisser";
    ShGlobal: "Global shortcuts", "Raccourcis globaux";
    ShAlt: "Mirror window (Alt +)", "Fenêtre miroir (Alt +)";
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
    Back: "Back", "Arrière";
    Front: "Front", "Avant";
    External: "Ext.", "Ext.";
    CameraSel: "Camera", "Caméra";
    Size: "Size", "Taille";
    HighSpeed: "High speed", "Haute vitesse";
    Torch: "Torch", "Lampe";
    Zoom: "Zoom", "Zoom";
    Vdisplay: "Virtual display", "Affichage virtuel";
    Width: "Width", "Largeur";
    Height: "Height", "Hauteur";
    Density: "Density", "Densité";
    Flex: "Resize with the window", "Adapter à la fenêtre";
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
    PathPh: "Default: scrcpy-bin next to the application", "Par défaut : scrcpy-bin à côté de l'application";
    Language: "Language", "Langue";
    Adb: "Connection", "Connexion";
    KillAdb: "Restart the adb server", "Redémarrer le serveur adb";
    ClearRecents: "Forget recent connections", "Oublier les connexions récentes";
    Close: "Close", "Fermer";
    Done: "Done", "Terminé";
    WifiTitle: "Connect over Wi-Fi", "Connexion en Wi-Fi";
    WifiSub: "Wireless debugging", "Débogage sans fil";
    SecConnect: "Connect to a device", "Connexion à un appareil";
    SecPair: "First time: pair the device", "Première connexion : associer l'appareil";
    PairHint: "Android 11 or later: on the device, open Wireless debugging, then Pair device with pairing code, and enter the address and code shown.", "Android 11 ou ultérieur : sur l'appareil, ouvrez Débogage sans fil, puis Associer l'appareil avec un code d'association, et saisissez l'adresse et le code affichés.";
    PairTitle: "Pair this device", "Associer cet appareil";
    PairNotReady: "Not ready to pair yet", "Pas encore prêt à être associé";
    PairNotReadyBody: "This device is not on its pairing screen yet. On the device, open Wireless debugging, then Pair device with pairing code. It will appear here, ready to pair.", "Cet appareil n'est pas encore sur son écran d'association. Sur l'appareil, ouvrez Débogage sans fil, puis Associer l'appareil avec un code d'association. Il apparaîtra alors ici, prêt à être associé.";
    PairSearching: "Looking for the pairing screen", "Recherche de l'écran d'association";
    PairCode: "Pairing code", "Code d'association";
    Cancel: "Cancel", "Annuler";
    Connecting: "Connecting", "Connexion en cours";
    ConnectedTo: "Connected to {a}", "Connecté à {a}";
    FailedTo: "Could not connect to {a}", "Connexion impossible à {a}";
    StalePort: "The port may have changed since the last connection. Open Wireless debugging on the device and read the current address.", "Le port a peut-être changé depuis la dernière connexion. Ouvrez Débogage sans fil sur l'appareil et relevez l'adresse actuelle.";
    Paired: "Paired with {a}", "Association réussie avec {a}";
    PairFail: "Pairing failed. The code may be wrong or expired.", "Échec de l'association. Le code est peut-être incorrect ou expiré.";
    ProtocolFault: "The adb server may be stuck. Restart it from the settings, then try again.", "Le serveur adb est peut-être bloqué. Redémarrez-le depuis les paramètres, puis réessayez.";
    AccentTitle: "Accent color", "Couleur d'accentuation";
    AccentSub: "Applied everywhere, in both themes", "Appliquée partout, dans les deux thèmes";
    Custom: "Custom", "Personnalisée";
    Reset: "Reset", "Réinitialiser";
    TShot: "Screenshot copied to the clipboard", "Capture copiée dans le presse-papiers";
    TShotFailed: "The mirror window could not be captured", "La fenêtre du miroir n'a pas pu être capturée";
    TExitError: "The session ended on an error, see the console", "La session s'est arrêtée sur une erreur, voir la console";
    TToolsReset: "The new scrcpy replaces the custom tools folder", "Le nouveau scrcpy remplace le dossier d'outils personnalisé";
    TNoWindow: "The mirror window is not open", "La fenêtre du miroir n'est pas ouverte";
    TSending: "Sending {a}", "Envoi de {a}";
    TSent: "{a} sent to Downloads", "{a} envoyé vers Téléchargements";
    TSendFailed: "{a} could not be sent", "{a} n'a pas pu être envoyé";
    TInstalled: "{a} installed", "{a} installé";
    TInstallFailed: "{a} could not be installed", "{a} n'a pas pu être installé";
    LogInstalling: "Installing {a}", "Installation de {a}";
    LogCommandFailed: "The command failed without any message", "La commande a échoué sans aucun message";
    LogAdded: "Device connected: {a}", "Appareil connecté : {a}";
    LogRemoved: "Device disconnected: {a}", "Appareil déconnecté : {a}";
    LogFound: "Devices found: {a}", "Appareils trouvés : {a}";
    NoCameras: "No camera could be listed on this device", "Aucune caméra n'a pu être listée sur cet appareil";
    AllFiles: "All files", "Tous les fichiers";
    HotkeyTaken: "Unavailable: another application already uses this shortcut", "Indisponible : une autre application utilise déjà ce raccourci";
    BackgroundTip: "Color around the picture. Leave empty for the scrcpy default.", "Couleur autour de l'image. Laisser vide pour la valeur par défaut de scrcpy.";
    Preset: "Preset", "Préréglage";
    TDrag: "Move the window with the mouse, click to drop it", "Déplacez la fenêtre à la souris, cliquez pour la déposer";
    TCleared: "Log cleared", "Journal effacé";
    TCopied: "Log copied", "Journal copié";
    TSaved: "Report saved", "Rapport enregistré";
    TAdb: "adb server restarted", "Serveur adb redémarré";
    TRecents: "Recent connections cleared", "Connexions récentes effacées";
    TEnabled: "Internet sharing enabled", "Partage Internet activé";
    TDisabled: "Internet sharing disabled", "Partage Internet désactivé";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_exists_in_both_languages_and_stays_clean() {
        for s in S::ALL {
            for lang in [Lang::En, Lang::Fr] {
                let t = s.text(lang);
                assert!(!t.trim().is_empty(), "{:?} is empty in {:?}", s, lang);
                assert!(!t.contains('\u{2014}'), "{:?} has a long dash in {:?}", s, lang);
            }
        }
    }

    #[test]
    fn placeholders_match_between_languages() {
        for s in S::ALL {
            for ph in ["{a}", "{v}"] {
                assert_eq!(s.text(Lang::En).contains(ph), s.text(Lang::Fr).contains(ph), "{:?} {}", s, ph);
            }
        }
    }

    #[test]
    fn french_never_addresses_the_user_informally() {
        for s in S::ALL {
            let t = s.text(Lang::Fr).to_lowercase();
            for word in [" tu ", " ton ", " ta ", " tes ", " toi "] {
                assert!(!format!(" {} ", t).contains(word), "{:?} uses the informal form", s);
            }
        }
    }
}
