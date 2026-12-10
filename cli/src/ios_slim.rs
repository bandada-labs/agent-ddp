//! Slim iOS simulators: the background services a test run does not need stay off from the first boot.
//!
//! The service table and the way it is applied come from simslim (https://github.com/MobAI-App/simslim, commit
//! 364ace3, profiles.go and disabled_store.go), ported to Rust:
//!
//! MIT License. Copyright (c) 2026 Interlap. Permission is hereby granted, free of charge, to any person obtaining a
//! copy of this software and associated documentation files (the "Software"), to deal in the Software without
//! restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute,
//! sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so,
//! subject to the following conditions: The above copyright notice and this permission notice shall be included in
//! all copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
//! KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
//! PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
//! CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
//! IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
//!
//! An iOS simulator's daemons are macOS processes, so each one turned off gives its memory back to the Mac at once
//! (simslim measured 4.0 GB down to 0.9 GB on an M1 Pro). launchd_sim reads its disable overrides from a host file
//! keyed by the UDID when it starts. A fresh clone is shut down, so ddp writes that file before the first boot:
//! no extra boot, no launchctl call per service. The file is a CoreSimulator detail, so ddp reads the state back
//! from the booted simulator and, when the runtime ignored the file, takes launchctl and one reboot instead.
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// The overrides file is a CoreSimulator detail, not an API: an engine hook (docs/hooks.md).
pub const HOOK: &str = "simulator.launchdOverrides";

pub struct Category {
    pub id: &'static str,
    pub name: &'static str,
    pub downside: &'static str,
    /// simslim's median gain in phys_footprint with only this category on, iOS 26.5; not additive.
    pub approx_memory_mb: u32,
    pub labels: &'static [&'static str],
    /// Shown for the record, never turned off: (label, why it stays on).
    pub always_enabled: &'static [(&'static str, &'static str)],
}

/// Every launchd label a slim boot may turn off, grouped by what stops working without them. A label can sit in more
/// than one category; keeping any of them keeps it on.
pub const CATEGORIES: &[Category] = &[
    Category {
        id: "widgets",
        name: "Widgets & Wallpaper",
        downside: "Home and Lock Screen widgets, wallpaper posters, and Live Activities stop updating.",
        approx_memory_mb: 675,
        labels: &[
            "com.apple.PosterBoard",
            "com.apple.chronod",
            "com.apple.liveactivitiesd",
            "com.apple.navd",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "siri",
        name: "Siri & Intelligence",
        downside: "Siri, speech features, and Apple Intelligence services are unavailable.",
        approx_memory_mb: 265,
        labels: &[
            "com.apple.assistant_cdmd",
            "com.apple.assistant_service",
            "com.apple.siriactionsd",
            "com.apple.siriinferenced",
            "com.apple.siriknowledged",
            "com.apple.sirittsd",
            "com.apple.siri.context.service",
            "com.apple.siri.acousticsignature",
            "com.apple.corespeechd",
            "com.apple.voiced",
            "com.apple.voicebankingd",
            "com.apple.speechmodeltrainingd",
            "com.apple.intelligenceplatformd",
            "com.apple.intelligencecontextd",
            "com.apple.intelligenceflowd",
            "com.apple.intelligencetasksd",
            "com.apple.generativeexperiencesd",
            "com.apple.knowledgeconstructiond",
            "com.apple.naturallanguaged",
            "com.apple.textunderstandingd",
            "com.apple.modelcatalogd",
            "com.apple.modelmanagerd",
            "com.apple.mlhostd",
            "com.apple.mlruntimed",
            "com.apple.suggestd",
            "com.apple.parsecd",
            "com.apple.parsec-fbf",
            "com.apple.proactiveeventtrackerd",
        ],
        always_enabled: &[
            ("com.apple.assistantd", "Hosts the dictation service; without it the system Spotlight app leaks memory."),
        ],
    },
    Category {
        id: "search",
        name: "Spotlight & Search",
        downside: "Spotlight and Settings search return no results, and Recents in Files and the document picker fails to load.",
        approx_memory_mb: 50,
        labels: &[
            "com.apple.searchd",
            "com.apple.searchtoold",
            "com.apple.spotlightknowledged",
            "com.apple.spotlightknowledged.updater",
            "com.apple.corespotlightservice",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "icloud",
        name: "iCloud & Apple Account",
        downside: "iCloud sync, Apple Account, Keychain, and backup workflows will not work.",
        approx_memory_mb: 100,
        labels: &[
            "com.apple.appleaccountd",
            "com.apple.appleaccounttransparencyd",
            "com.apple.appleidsetupd",
            "com.apple.akd",
            "com.apple.amsaccountsd",
            "com.apple.amsengagementd",
            "com.apple.amsondevicestoraged",
            "com.apple.cloudd",
            "com.apple.cloudphotod",
            "com.apple.ckdiscretionaryd",
            "com.apple.cloudsettingssyncagent",
            "com.apple.bird",
            "com.apple.syncdefaultsd",
            "com.apple.cdpd",
            "com.apple.sosd",
            "com.apple.SecureBackupDaemon",
            "com.apple.TrustedPeersHelper",
            "com.apple.protectedcloudstorage.protectedcloudkeysyncing",
            "com.apple.icloudmailagent",
            "com.apple.icloudsubscriptionoptimizerd",
            "com.apple.communicationtrustd",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "store",
        name: "App Store, Push & Media",
        downside: "Remote push notifications and StoreKit or App Store testing will not work.",
        approx_memory_mb: 80,
        labels: &[
            "com.apple.appstored",
            "com.apple.appstorecomponentsd",
            "com.apple.apsd",
            "com.apple.itunescloudd",
            "com.apple.itunesstored",
            "com.apple.storekitd",
            "com.apple.amsaccountsd",
            "com.apple.amsengagementd",
            "com.apple.amsondevicestoraged",
            "com.apple.passd",
            "com.apple.financed",
            "com.apple.videosubscriptionsd",
            "com.apple.assetsubscriptiond",
            "com.apple.musicd",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "pim",
        name: "Mail, Calendar & Contacts",
        downside: "Contacts, Calendar, Reminders, and Mail-backed pickers or sync may fail.",
        approx_memory_mb: 80,
        labels: &[
            "com.apple.email.maild",
            "com.apple.exchangesyncd",
            "com.apple.dataaccess.dataaccessd",
            "com.apple.calaccessd",
            "com.apple.remindd",
            "com.apple.contactsd",
            "com.apple.contacts.postersyncd",
            "com.apple.peopled",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "web",
        name: "Safari Sync & Web Services",
        downside: "Universal links and Safari sync or background web services will not work.",
        approx_memory_mb: 50,
        labels: &[
            "com.apple.SafariBookmarksSyncAgent",
            "com.apple.Safari.History",
            "com.apple.Safari.passwordbreachd",
            "com.apple.Safari.SafeBrowsing.Service",
            "com.apple.safarifetcherd",
            "com.apple.WebBookmarks.webbookmarksd",
            "com.apple.webkit.adattributiond",
            "com.apple.webkit.webpushd",
            "com.apple.webprivacyd",
            "com.apple.swcd",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "family",
        name: "Family & Screen Time",
        downside: "Family Sharing, Screen Time, and usage tracking stop working.",
        approx_memory_mb: 65,
        labels: &[
            "com.apple.familycircled",
            "com.apple.FamilyControlsAgent",
            "com.apple.familynotification",
            "com.apple.askpermissiond",
            "com.apple.asktod",
            "com.apple.ScreenTimeAgent",
            "com.apple.ScreenTimeSettingsAgent",
            "com.apple.UsageTrackingAgent",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "health",
        name: "Health, Home & Fitness",
        downside: "HealthKit, HomeKit, and Fitness integrations will not work.",
        approx_memory_mb: 135,
        labels: &[
            "com.apple.healthd",
            "com.apple.healthappd",
            "com.apple.healthcontentd",
            "com.apple.healtheventsd",
            "com.apple.healthrecordsd",
            "com.apple.finhealthd",
            "com.apple.homed",
            "com.apple.homeeventsd",
            "com.apple.fitcore",
            "com.apple.fitcore.session",
            "com.apple.fitnesscoachingd",
            "com.apple.fitnessintelligenced",
            "com.apple.activityawardsd",
            "com.apple.activitysharingd",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "photos",
        name: "Photos & Media Analysis",
        downside: "Photo picker, Photos-library workflows, and media analysis may fail.",
        approx_memory_mb: 60,
        labels: &[
            "com.apple.photoanalysisd",
            "com.apple.photosface",
            "com.apple.mediaanalysisd",
            "com.apple.mediaanalysisd.service",
            "com.apple.mediastream.mstreamd",
            "com.apple.medialibraryd",
            "com.apple.assetsd",
            "com.apple.assetsd.nebulad",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "apps",
        name: "News, Weather, Maps & Games",
        downside: "News, Weather, Maps background data, and game-controller services are unavailable.",
        approx_memory_mb: 90,
        labels: &[
            "com.apple.newsd",
            "com.apple.weatherd",
            "com.apple.Maps.mapssyncd",
            "com.apple.Maps.mapspushd",
            "com.apple.Maps.geocorrectiond",
            "com.apple.maps.destinationd",
            "com.apple.MapKit.SnapshotService",
            "com.apple.jetpackassetd",
            "com.apple.tipsd",
            "com.apple.gamesaved",
            "com.apple.GameController.gamecontrollerd",
        ],
        always_enabled: &[
            ("com.apple.gamed", "Required for timely XCUITest app launches (DTServiceHub / GameKit)."),
        ],
    },
    Category {
        id: "messaging",
        name: "Messaging & FaceTime",
        downside: "iMessage, FaceTime, and related identity services will not work.",
        approx_memory_mb: 60,
        labels: &[
            "com.apple.identityservicesd",
            "com.apple.ids_simd",
            "com.apple.imautomatichistorydeletionagent",
            "com.apple.imcore.imtransferagent",
            "com.apple.imdpersistence.IMDPersistenceAgent",
            "com.apple.facetimemessagestored",
            "com.apple.telephonyutilities.callservicesd",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "connectivity",
        name: "Sharing & Device Connectivity",
        downside: "AirDrop, Continuity, CarPlay, Watch, and Find My connectivity will not work.",
        approx_memory_mb: 65,
        labels: &[
            "com.apple.rapportd",
            "com.apple.companiond",
            "com.apple.carkitd",
            "com.apple.wcd",
            "com.apple.tvremoted",
            "com.apple.avatarsd",
            "com.apple.stickersd",
            "com.apple.sociallayerd",
            "com.apple.announced",
            "com.apple.navd",
            "com.apple.findmy.findmylocated",
        ],
        always_enabled: &[
            ("com.apple.sharingd", "Required for system share sheets."),
        ],
    },
    Category {
        id: "telemetry",
        name: "Ads, Diagnostics & Telemetry",
        downside: "DeviceCheck plus analytics, diagnostics, and feedback services are unavailable.",
        approx_memory_mb: 105,
        labels: &[
            "com.apple.ap.adprivacyd",
            "com.apple.ap.promotedcontentd",
            "com.apple.diagnosticextensionsd",
            "com.apple.feedbackd",
            "com.apple.rtcreportingd",
            "com.apple.securityuploadd",
            "com.apple.geoanalyticsd",
            "com.apple.triald",
            "com.apple.followupd",
            "com.apple.purplebuddy.budd",
            "com.apple.devicecheckd",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "mdm",
        name: "Device Management",
        downside: "Declarative device management, and MDM or configuration-profile workflows that use it, will not work.",
        approx_memory_mb: 10,
        labels: &[
            "com.apple.remotemanagementd",
            "com.apple.RemoteManagementAgent",
            "com.apple.managedassetsd",
        ],
        always_enabled: &[
        ],
    },
    Category {
        id: "other",
        name: "Other Background Services",
        downside: "Wallet, App Clips, accessibility asset downloads, merchant, business, and miscellaneous background services are unavailable.",
        approx_memory_mb: 225,
        labels: &[
            "com.apple.financed",
            "com.apple.passd",
            "com.apple.merchantd",
            "com.apple.coreidvd",
            "com.apple.businessservicesd",
            "com.apple.deviceaccessd",
            "com.apple.replicatord",
            "com.apple.linkd",
            "com.apple.ind",
            "com.apple.storagedatad",
            "com.apple.StatusKitAgent",
            "com.apple.countryd",
            "com.apple.mobileassetd",
            "com.apple.managedconfiguration.passcodenagd",
            "com.apple.accessibility.axassetsd",
            "com.apple.ClipServices.clipserviced",
        ],
        always_enabled: &[
        ],
    },
];

/// iOS 17 and 18.0-18.3 hold the overrides in memory only, so a reboot comes back stock (simslim, checked there).
pub fn persists_overrides(ios_version: (u32, u32)) -> bool {
    ios_version >= (18, 5)
}

/// The labels to turn off: every category's, less the categories and labels in `keep` (comma separated).
/// Err names what `keep` held that is neither a category nor a label of the table.
pub fn wanted_off(keep: Option<&str>) -> Result<BTreeSet<&'static str>, Vec<String>> {
    let kept: Vec<&str> =
        keep.map(|keep| keep.split(',').map(str::trim).filter(|k| !k.is_empty()).collect()).unwrap_or_default();
    let unknown: Vec<String> = kept
        .iter()
        .filter(|k| !CATEGORIES.iter().any(|c| c.id == **k || c.labels.contains(k)))
        .map(|k| k.to_string())
        .collect();
    if !unknown.is_empty() {
        return Err(unknown);
    }
    let kept_labels: BTreeSet<&str> = CATEGORIES
        .iter()
        .filter(|c| kept.contains(&c.id))
        .flat_map(|c| c.labels.iter().copied())
        .chain(kept.iter().copied())
        .collect();
    Ok(CATEGORIES.iter().flat_map(|c| c.labels.iter().copied()).filter(|l| !kept_labels.contains(l)).collect())
}

/// The categories one per line, for an answer that has to name them: id, what it holds, what stops working.
pub fn categories_text() -> String {
    CATEGORIES
        .iter()
        .map(|c| {
            let stays_on =
                c.always_enabled.iter().map(|(label, why)| format!(" {label} stays on: {why}")).collect::<String>();
            format!("{} ({}, about {} MB): {}{stays_on}", c.id, c.name, c.approx_memory_mb, c.downside)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// launchd_sim is a host process: its overrides live beside the device's launchd.log, not in the device data, so
/// they survive `simctl erase` and not `simctl clone`.
pub fn store_dir(udid: &str) -> PathBuf {
    PathBuf::from(format!("/private/var/tmp/com.apple.CoreSimulator.SimDevice.{udid}"))
}

fn store_path(udid: &str) -> PathBuf {
    store_dir(udid).join("disabled.plist")
}

/// The labels the store marks disabled; None when the simulator has no store (nothing was ever disabled).
pub fn store_disabled(udid: &str) -> Option<BTreeSet<String>> {
    let text = std::fs::read_to_string(store_path(udid)).ok()?;
    Some(parse_store(&text).into_iter().filter(|(_, disabled)| *disabled).map(|(label, _)| label).collect())
}

/// Adds `labels` as disabled to the store, every other entry as it was (the runtime writes its own explicit enables
/// there). Written to a temporary file and renamed, so launchd_sim never reads half a file.
pub fn write_store(udid: &str, labels: &BTreeSet<&str>) -> std::io::Result<()> {
    let mut entries = std::fs::read_to_string(store_path(udid)).map(|text| parse_store(&text)).unwrap_or_default();
    for label in labels {
        entries.insert(label.to_string(), true);
    }
    std::fs::create_dir_all(store_dir(udid))?;
    let temporary = store_dir(udid).join("disabled.plist.ddp");
    std::fs::write(&temporary, encode_store(&entries))?;
    std::fs::rename(temporary, store_path(udid))
}

/// The flat `<key>label</key><true/>|<false/>` dict launchd_sim writes; anything else in it is skipped.
fn parse_store(text: &str) -> BTreeMap<String, bool> {
    let mut entries = BTreeMap::new();
    let mut rest = text;
    while let Some(start) = rest.find("<key>") {
        let after_key = &rest[start + 5..];
        let Some(end) = after_key.find("</key>") else { break };
        let label = unescape(&after_key[..end]);
        let value = after_key[end + 6..].trim_start();
        if value.starts_with("<true/>") {
            entries.insert(label, true);
        } else if value.starts_with("<false/>") {
            entries.insert(label, false);
        }
        rest = &after_key[end + 6..];
    }
    entries
}

fn encode_store(entries: &BTreeMap<String, bool>) -> String {
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n",
    );
    for (label, disabled) in entries {
        let value = if *disabled { "<true/>" } else { "<false/>" };
        text.push_str(&format!("\t<key>{}</key>\n\t{value}\n", escape(label)));
    }
    text.push_str("</dict>\n</plist>\n");
    text
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// The labels `launchctl print-disabled system` shows disabled: lines like `"com.apple.x" => disabled` (or `true`
/// on older runtimes).
pub fn parse_disabled(output: &str) -> BTreeSet<String> {
    output
        .lines()
        .filter_map(|line| {
            let (_, rest) = line.split_once('"')?;
            let (label, value) = rest.split_once('"')?;
            let value = value.split_once("=>")?.1.trim();
            (value.starts_with("disabled") || value.starts_with("true")).then(|| label.to_string())
        })
        .collect()
}

/// The iOS version in a runtime identifier: `com.apple.CoreSimulator.SimRuntime.iOS-26-0` is (26, 0).
pub fn runtime_version(runtime: &str) -> Option<(u32, u32)> {
    let version = runtime.rsplit_once(".iOS-")?.1;
    let mut parts = version.split('-').map(|part| part.parse::<u32>());
    Some((parts.next()?.ok()?, parts.next().and_then(Result::ok).unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_simslims_whole() {
        assert_eq!(CATEGORIES.len(), 16);
        let labels: BTreeSet<&str> = CATEGORIES.iter().flat_map(|c| c.labels.iter().copied()).collect();
        assert_eq!(wanted_off(None).unwrap(), labels);
        assert!(labels.contains("com.apple.assistant_service"));
        assert!(labels.contains("com.apple.PosterBoard"));
    }

    #[test]
    fn keeping_a_category_keeps_its_labels_also_where_another_category_lists_them() {
        let off = wanted_off(Some("widgets")).unwrap();
        assert!(!off.contains("com.apple.PosterBoard"));
        // navd is in widgets and in connectivity: keeping widgets keeps it.
        assert!(!off.contains("com.apple.navd"));
        assert!(off.contains("com.apple.assistant_service"));
    }

    #[test]
    fn keeps_single_labels_and_names_the_unknown_ones() {
        let off = wanted_off(Some("com.apple.assistant_service, search")).unwrap();
        assert!(!off.contains("com.apple.assistant_service"));
        assert!(off.contains("com.apple.siriactionsd"));
        assert_eq!(wanted_off(Some("siri,nothing,com.example.x")).unwrap_err(), vec!["nothing", "com.example.x"]);
    }

    #[test]
    fn reads_and_writes_the_store_in_launchds_shape() {
        let text = "<plist version=\"1.0\">\n<dict>\n\t<key>com.apple.a</key>\n\t<false/>\n\t<key>com.apple.b</key>\n\t<true/>\n</dict>\n</plist>\n";
        let entries = parse_store(text);
        assert_eq!(entries.get("com.apple.a"), Some(&false));
        assert_eq!(entries.get("com.apple.b"), Some(&true));
        assert_eq!(parse_store(&encode_store(&entries)), entries);
        assert!(encode_store(&entries).contains("\t<key>com.apple.a</key>\n\t<false/>\n"));
    }

    #[test]
    fn reads_print_disabled() {
        let output = "disabled services = {\n\t\"com.apple.a\" => disabled\n\t\"com.apple.b\" => enabled\n\t\"com.apple.c\" => true\n}\n";
        let disabled = parse_disabled(output);
        assert_eq!(disabled.into_iter().collect::<Vec<_>>(), vec!["com.apple.a", "com.apple.c"]);
    }

    #[test]
    fn reads_the_runtime_version_and_the_persistence_gate() {
        assert_eq!(runtime_version("com.apple.CoreSimulator.SimRuntime.iOS-26-0"), Some((26, 0)));
        assert_eq!(runtime_version("com.apple.CoreSimulator.SimRuntime.iOS-18-5"), Some((18, 5)));
        assert_eq!(runtime_version("com.apple.CoreSimulator.SimRuntime.watchOS-11-5"), None);
        assert!(persists_overrides((18, 5)) && persists_overrides((26, 0)));
        assert!(!persists_overrides((18, 3)) && !persists_overrides((17, 5)));
    }
}
