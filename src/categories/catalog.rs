use serde::Serialize;

pub const ICONS: &[&str] = &[
    "food",
    "transport",
    "shopping",
    "bills",
    "housing",
    "health",
    "entertainment",
    "subscription",
    "education",
    "family",
    "travel",
    "other",
];

pub const COLORS: &[&str] = &[
    "amber", "blue", "rose", "violet", "teal", "red", "indigo", "purple", "lime", "pink", "cyan", "slate",
];

#[derive(Serialize)]
pub struct DefaultCategory {
    pub key: &'static str,
    pub en: &'static str,
    pub th: &'static str,
    pub color: &'static str,
}

impl DefaultCategory {
    /// Compares an already-lowercased name with this category's labels in every UI language.
    pub fn matches_label(&self, normalized: &str) -> bool {
        self.en.to_lowercase() == normalized || self.th.to_lowercase() == normalized
    }
}

pub fn default_by_key(key: &str) -> Option<&'static DefaultCategory> {
    DEFAULTS.iter().find(|category| category.key == key)
}

pub const DEFAULTS: &[DefaultCategory] = &[
    DefaultCategory {
        key: "food",
        en: "Food & Drinks",
        th: "อาหารและเครื่องดื่ม",
        color: "amber",
    },
    DefaultCategory {
        key: "transport",
        en: "Transportation",
        th: "การเดินทาง",
        color: "blue",
    },
    DefaultCategory {
        key: "shopping",
        en: "Shopping",
        th: "ช้อปปิ้ง",
        color: "rose",
    },
    DefaultCategory {
        key: "bills",
        en: "Bills & Utilities",
        th: "ค่าบิลและสาธารณูปโภค",
        color: "violet",
    },
    DefaultCategory {
        key: "housing",
        en: "Housing",
        th: "ที่พัก / ค่าเช่า",
        color: "teal",
    },
    DefaultCategory {
        key: "health",
        en: "Health",
        th: "สุขภาพ",
        color: "red",
    },
    DefaultCategory {
        key: "entertainment",
        en: "Entertainment",
        th: "ความบันเทิง",
        color: "indigo",
    },
    DefaultCategory {
        key: "subscription",
        en: "Subscriptions",
        th: "Subscription",
        color: "purple",
    },
    DefaultCategory {
        key: "education",
        en: "Education",
        th: "การศึกษา",
        color: "lime",
    },
    DefaultCategory {
        key: "family",
        en: "Family",
        th: "ครอบครัว",
        color: "pink",
    },
    DefaultCategory {
        key: "travel",
        en: "Travel",
        th: "ท่องเที่ยว",
        color: "cyan",
    },
    DefaultCategory {
        key: "other",
        en: "Other",
        th: "อื่น ๆ",
        color: "slate",
    },
];
