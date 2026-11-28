//! Strings the Rust side shows directly to the user (notifications, tray menu).
//! All other UI text lives in the frontend translation tables.

pub fn prayer_name(lang: &str, id: &str) -> &'static str {
    match (lang, id) {
        ("ru", "fajr") => "Фаджр",
        ("ru", "sunrise") => "Восход",
        ("ru", "dhuhr") => "Зухр",
        ("ru", "asr") => "Аср",
        ("ru", "maghrib") => "Магриб",
        ("ru", "isha") => "Иша",
        ("en", "fajr") => "Fajr",
        ("en", "sunrise") => "Sunrise",
        ("en", "dhuhr") => "Dhuhr",
        ("en", "asr") => "Asr",
        ("en", "maghrib") => "Maghrib",
        ("en", "isha") => "Isha",
        (_, "fajr") => "Bomdod",
        (_, "sunrise") => "Quyosh",
        (_, "dhuhr") => "Peshin",
        (_, "asr") => "Asr",
        (_, "maghrib") => "Shom",
        (_, "isha") => "Xufton",
        _ => "",
    }
}

pub fn notification_title(lang: &str) -> &'static str {
    match lang {
        "ru" => "Время намаза",
        "en" => "Prayer Times",
        _ => "Namoz vaqtlari",
    }
}

pub fn notification_body(lang: &str, id: &str) -> String {
    let name = prayer_name(lang, id);
    match lang {
        "ru" => format!("До намаза {name} осталось 5 минут!"),
        "en" => format!("5 minutes until {name} prayer!"),
        _ => format!("{name} namoziga 5 daqiqa qoldi!"),
    }
}

pub fn test_notification_body(lang: &str) -> &'static str {
    match lang {
        "ru" => "Уведомления работают. Напоминание придёт за 5 минут до намаза.",
        "en" => "Notifications are working. You will be reminded 5 minutes before each prayer.",
        _ => "Bildirishnomalar ishlayapti. Har bir namozdan 5 daqiqa oldin eslatiladi.",
    }
}

pub struct TrayLabels {
    pub show: &'static str,
    pub hide: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
    pub next: &'static str,
}

pub fn tray_labels(lang: &str) -> TrayLabels {
    match lang {
        "ru" => TrayLabels { show: "Показать виджет", hide: "Скрыть виджет", settings: "Настройки", quit: "Выход", next: "Следующий намаз" },
        "en" => TrayLabels { show: "Show widget", hide: "Hide widget", settings: "Settings", quit: "Quit", next: "Next prayer" },
        _ => TrayLabels { show: "Vidjetni ko'rsatish", hide: "Vidjetni yashirish", settings: "Sozlamalar", quit: "Chiqish", next: "Keyingi namoz" },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_texts_match_spec() {
        assert_eq!(notification_body("uz", "fajr"), "Bomdod namoziga 5 daqiqa qoldi!");
        assert_eq!(notification_body("uz", "dhuhr"), "Peshin namoziga 5 daqiqa qoldi!");
        assert_eq!(notification_body("uz", "asr"), "Asr namoziga 5 daqiqa qoldi!");
        assert_eq!(notification_body("uz", "maghrib"), "Shom namoziga 5 daqiqa qoldi!");
        assert_eq!(notification_body("uz", "isha"), "Xufton namoziga 5 daqiqa qoldi!");
        assert_eq!(notification_body("en", "asr"), "5 minutes until Asr prayer!");
        assert_eq!(notification_body("ru", "isha"), "До намаза Иша осталось 5 минут!");
    }
}
