//! What `ddp up` turns off on an Android emulator by default: built-in apps that run in the background of an idle
//! emulator and that a UI test of another app does not need, grouped in categories the way `ios_slim` groups the
//! simulator's services, so `--keep` can name a category or a package.
//!
//! On ddp_base (API 36, google_apis) the whole list took 12.4 CPU seconds a minute of an idle emulator, 4.3 with it
//! off, and about 470 MB of the guest's memory (the host's stays the same: the guest keeps the pages it touched).
//! There is no number per category: only the whole list was measured. The keyboard, the launcher, Settings (the
//! focus check opens it), System UI, Play services and WebView are in no category and stay on.

use std::collections::BTreeSet;

pub struct Category {
    pub id: &'static str,
    pub name: &'static str,
    /// What a test loses with the category off.
    pub downside: &'static str,
    pub packages: &'static [&'static str],
}

pub const CATEGORIES: &[Category] = &[
    Category {
        id: "browser",
        name: "Chrome",
        downside: "a link the app opens outside itself finds no browser",
        packages: &["com.android.chrome"],
    },
    Category {
        id: "assistant",
        name: "Search, Assistant & Speech",
        downside: "no Google search widget, Assistant, on-device suggestions or text to speech",
        packages: &[
            "com.google.android.googlequicksearchbox",
            "com.google.android.as",
            "com.google.android.as.oss",
            "com.google.android.settings.intelligence",
            "com.google.android.tts",
        ],
    },
    Category {
        id: "phone",
        name: "Phone, Messages & Contacts",
        downside: "an SMS or call intent finds no app; the contacts provider itself stays on",
        packages: &["com.google.android.dialer", "com.google.android.apps.messaging", "com.google.android.contacts"],
    },
    Category {
        id: "google",
        name: "Google apps",
        downside: "no Gmail, Calendar, Drive, Maps, Photos or YouTube for a share or a deep link",
        packages: &[
            "com.google.android.gm",
            "com.google.android.calendar",
            "com.google.android.apps.docs",
            "com.google.android.apps.maps",
            "com.google.android.apps.photos",
            "com.google.android.youtube",
            "com.google.android.apps.youtube.music",
        ],
    },
    Category {
        id: "files",
        name: "Files",
        downside: "the system file picker: an app's \"choose a file\" opens nothing",
        packages: &["com.google.android.documentsui"],
    },
    Category {
        id: "system",
        name: "System extras",
        downside: "no Safety hub, wallpaper picker, Digital Wellbeing, or clock and alarms",
        packages: &[
            "com.google.android.apps.safetyhub",
            "com.google.android.apps.wallpaper",
            "com.google.android.apps.wellbeing",
            "com.google.android.deskclock",
        ],
    },
];

/// The packages slim turns off once `keep` (categories or packages, comma separated) is left on, or the entries of
/// `keep` that are neither.
pub fn wanted_off(keep: Option<&str>) -> Result<BTreeSet<&'static str>, Vec<String>> {
    let kept: Vec<&str> =
        keep.map(|keep| keep.split(',').map(str::trim).filter(|entry| !entry.is_empty()).collect()).unwrap_or_default();
    let unknown: Vec<String> = kept
        .iter()
        .filter(|entry| !CATEGORIES.iter().any(|c| c.id == **entry || c.packages.contains(entry)))
        .map(|entry| entry.to_string())
        .collect();
    if !unknown.is_empty() {
        return Err(unknown);
    }
    Ok(CATEGORIES
        .iter()
        .filter(|c| !kept.contains(&c.id))
        .flat_map(|c| c.packages.iter().copied())
        .filter(|package| !kept.contains(package))
        .collect())
}

/// One line per category, for the `next` of a refused `--keep`.
pub fn categories_text() -> String {
    CATEGORIES
        .iter()
        .map(|c| format!("{} ({}): {}; {}", c.id, c.name, c.downside, c.packages.join(", ")))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_categories_hold_the_measured_list_once() {
        let all: Vec<&str> = CATEGORIES.iter().flat_map(|c| c.packages.iter().copied()).collect();
        let unique: BTreeSet<&str> = all.iter().copied().collect();
        assert_eq!((all.len(), unique.len()), (21, 21));
        assert_eq!(wanted_off(None).unwrap(), unique);
    }

    #[test]
    fn keeps_a_category_or_a_package() {
        let off = wanted_off(Some("phone, com.android.chrome")).unwrap();
        assert_eq!(off.len(), 17);
        assert!(!off.contains("com.google.android.dialer") && !off.contains("com.android.chrome"));
        assert!(off.contains("com.google.android.gm"));
    }

    #[test]
    fn names_what_it_does_not_know() {
        assert_eq!(wanted_off(Some("files,com.example.app,nothing")).unwrap_err(), ["com.example.app", "nothing"]);
    }

    #[test]
    fn the_text_names_each_category_and_its_packages() {
        let text = categories_text();
        assert_eq!(text.lines().count(), CATEGORIES.len());
        assert!(
            text.contains("browser (Chrome): a link the app opens outside itself finds no browser; com.android.chrome")
        );
    }
}
