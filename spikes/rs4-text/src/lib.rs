//! Shared sample strings (one per `$TS` language, 29 entries) and font helpers.

/// (language tag, is RTL, sample text). Samples are short UI-like sentences.
pub const SAMPLES: &[(&str, bool, &str)] = &[
    ("ar", true, "تم حفظ لقطة الشاشة في السجل (٣ ملفات)"),
    ("cs", false, "Snímek obrazovky byl uložen do historie"),
    ("da", false, "Skærmbilledet blev gemt i historikken"),
    ("nl", false, "Schermafbeelding opgeslagen in de geschiedenis"),
    ("en", false, "Screenshot saved to history (3 files)"),
    ("fr", false, "Capture d'écran enregistrée dans l'historique"),
    ("de", false, "Screenshot im Verlauf gespeichert, größer"),
    ("he", true, "צילום המסך נשמר בהיסטוריה (3 קבצים)"),
    ("hi", false, "स्क्रीनशॉट इतिहास में सहेजा गया (क्षत्रिय, श्रीमान)"),
    ("hu", false, "A képernyőkép elmentve az előzményekbe"),
    ("id", false, "Tangkapan layar disimpan ke riwayat"),
    ("it", false, "Schermata salvata nella cronologia"),
    ("ja", false, "スクリーンショットを履歴に保存しました"),
    ("ko", false, "스크린샷이 기록에 저장되었습니다"),
    ("es-MX", false, "Captura de pantalla guardada en el historial"),
    ("fa", true, "تصویر صفحه در تاریخچه ذخیره شد (۳ فایل)"),
    ("pl", false, "Zrzut ekranu zapisano w historii"),
    ("pt", false, "Captura de ecrã guardada no histórico"),
    ("pt-BR", false, "Captura de tela salva no histórico"),
    ("ro", false, "Captura de ecran a fost salvată în istoric"),
    ("ru", false, "Снимок экрана сохранён в истории"),
    ("zh-CN", false, "屏幕截图已保存到历史记录"),
    ("es", false, "Captura de pantalla guardada en el historial"),
    ("sv", false, "Skärmdumpen sparades i historiken"),
    ("th", false, "บันทึกภาพหน้าจอลงในประวัติแล้ว"),
    ("zh-TW", false, "螢幕擷取畫面已儲存至歷史記錄"),
    ("tr", false, "Ekran görüntüsü geçmişe kaydedildi"),
    ("uk", false, "Знімок екрана збережено в історії"),
    ("vi", false, "Đã lưu ảnh chụp màn hình vào lịch sử"),
];

pub const ARIAL_UNICODE: &str = "/Library/Fonts/Arial Unicode.ttf";
/// (path, ttc index) system faces used as fallbacks, in priority order.
pub const SYSTEM_FALLBACKS: &[(&str, u32)] = &[
    ("/System/Library/Fonts/Helvetica.ttc", 0),
    ("/System/Library/Fonts/GeezaPro.ttc", 0),
    ("/System/Library/Fonts/SFHebrew.ttf", 0),
    ("/System/Library/Fonts/Thonburi.ttc", 0),
    ("/System/Library/Fonts/Supplemental/Devanagari Sangam MN.ttc", 0),
    ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
    ("/System/Library/Fonts/AppleSDGothicNeo.ttc", 0),
    ("/Library/Fonts/Arial Unicode.ttf", 0),
];
