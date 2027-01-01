//! The backgrounds of the Korean launcher, and how the window shows each one.
use crate::{settings::Art, text::t};
use gpui::SharedString;

#[derive(Clone, Copy)]
pub enum Expansion {
    RealmReborn,
    Heavensward,
    Stormblood,
    Shadowbringers,
    Endwalker,
    Dawntrail,
}

/// In the order of the picker: a row of light pictures above a row of dark ones, and in each row
/// two for every expansion. The names in the settings file are those of `Art`.
pub struct Backdrop {
    pub art: Art,
    pub expansion: Expansion,
    /// On the server, in the folder `art::SOURCE`.
    pub file: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    /// Larger than the window, from its left edge, so that nobody hides behind the panel.
    pub zoom: f32,
    /// Which part of the height that is too much is cut off at the top.
    pub focus: f32,
    /// Left, top and side of the square in the small version that the picker shows.
    pub thumb: [u32; 3],
    /// The panel, the menus, the accent, the accent under the pointer, and the progress bar.
    /// White text has a contrast of at least 4.5:1 on the first four.
    pub colors: [u32; 5],
}

impl Backdrop {
    pub fn name(&self) -> SharedString {
        match self.art {
            Art::WhiteMage => t!("art-white-mage"),
            Art::Chocobos => t!("art-chocobos"),
            Art::Dragon => t!("art-dragon"),
            Art::Manacutters => t!("art-manacutters"),
            Art::RedMage => t!("art-red-mage"),
            Art::Monks => t!("art-monks"),
            Art::SinEater => t!("art-sin-eater"),
            Art::Yshtola => t!("art-yshtola"),
            Art::Alisaie => t!("art-alisaie"),
            Art::Alphinaud => t!("art-alphinaud"),
            Art::Viper => t!("art-viper"),
            Art::Graha => t!("art-graha"),
            Art::Warrior => t!("art-warrior"),
            Art::BlackMage => t!("art-black-mage"),
            Art::Astrologian => t!("art-astrologian"),
            Art::Dragoon => t!("art-dragoon"),
            Art::Samurai => t!("art-samurai"),
            Art::Zenos => t!("art-zenos"),
            Art::DarkKnight => t!("art-dark-knight"),
            Art::Thancred => t!("art-thancred"),
            Art::Paladin => t!("art-paladin"),
            Art::Venat => t!("art-venat"),
            Art::Krile => t!("art-krile"),
            Art::Erenville => t!("art-erenville"),
        }
    }

    pub fn expansion(&self) -> SharedString {
        match self.expansion {
            Expansion::RealmReborn => t!("expansion-realm-reborn"),
            Expansion::Heavensward => t!("expansion-heavensward"),
            Expansion::Stormblood => t!("expansion-stormblood"),
            Expansion::Shadowbringers => t!("expansion-shadowbringers"),
            Expansion::Endwalker => t!("expansion-endwalker"),
            Expansion::Dawntrail => t!("expansion-dawntrail"),
        }
    }
}

/// How many there are in a row.
pub const COLUMNS: usize = 12;

pub fn about(art: Art) -> &'static Backdrop {
    &BACKDROPS[art as usize]
}

// `about` counts on the order.
const _: () = {
    let mut index = 0;
    while index < BACKDROPS.len() {
        assert!(BACKDROPS[index].art as usize == index);
        index += 1;
    }
};

pub static BACKDROPS: [Backdrop; 2 * COLUMNS] = [
    Backdrop {
        art: Art::WhiteMage,
        expansion: Expansion::RealmReborn,
        file: "Light_BG_1.jpg",
        size: 604_844,
        sha256: "b02ee064d0c4b21e0b51cd3c45c65ef5846e90294e6e8ecebbe1bc80776347e3",
        zoom: 1.45,
        focus: 0.8,
        thumb: [85, 60, 300],
        colors: [0x0f1f14, 0x203628, 0xbe3b2c, 0xcd4939, 0xfda293],
    },
    Backdrop {
        art: Art::Chocobos,
        expansion: Expansion::RealmReborn,
        file: "Light_BG_2.jpg",
        size: 1_878_034,
        sha256: "b3f7dd0cbe5b27956ab72d31d4b184a57cd5e83f3e73cf953787ae2f8ed67357",
        zoom: 1.0,
        focus: 0.5,
        thumb: [10, 20, 250],
        colors: [0x031c30, 0x10334e, 0xaf4d01, 0xc05604, 0xf8a87e],
    },
    Backdrop {
        art: Art::Dragon,
        expansion: Expansion::Heavensward,
        file: "Light_BG_3.jpg",
        size: 674_641,
        sha256: "6ca62c311765dc1f7b7e57ce96f5d25f5133311a8ebaf28a17ebc753cc4f353f",
        zoom: 1.0,
        focus: 0.5,
        thumb: [310, 0, 240],
        colors: [0x0d1b2f, 0x1e314c, 0x2c64d2, 0x3871e0, 0x9bbeff],
    },
    Backdrop {
        art: Art::Manacutters,
        expansion: Expansion::Heavensward,
        file: "Light_BG_4.jpg",
        size: 1_023_387,
        sha256: "850c90ce0474c3f9e2c8721e37130c0bf7e38fe5c0632442c428cd924ee7d98a",
        zoom: 1.1,
        focus: 0.5,
        thumb: [170, 60, 250],
        colors: [0x031c33, 0x113251, 0x036eae, 0x057bc1, 0x80c5ff],
    },
    Backdrop {
        art: Art::RedMage,
        expansion: Expansion::Stormblood,
        file: "Light_BG_5.jpg",
        size: 555_542,
        sha256: "32bcf0f0e1dcfd6e271f4dd078eaf6f970cb8067690b5bc6ecc97e854c26e61e",
        zoom: 1.15,
        focus: 0.2,
        thumb: [215, 0, 230],
        colors: [0x0e1c28, 0x203242, 0xcc2437, 0xda3543, 0xfda19e],
    },
    Backdrop {
        art: Art::Monks,
        expansion: Expansion::Stormblood,
        file: "Light_BG_6.jpg",
        size: 443_262,
        sha256: "ed9a73b548671a108c400c51e1dd27f300b602fadb302744a37bc7cd240aaebd",
        zoom: 1.3,
        focus: 0.3,
        thumb: [130, 0, 362],
        colors: [0x20171f, 0x382c36, 0x016cbb, 0x0578ce, 0x89c3fe],
    },
    Backdrop {
        art: Art::SinEater,
        expansion: Expansion::Shadowbringers,
        file: "Light_BG_7.jpg",
        size: 540_885,
        sha256: "286435758852051c351446124844a2d4cdc10d27571bb399d8719d1cf6c2cd02",
        zoom: 1.2,
        focus: 0.3,
        thumb: [280, 30, 230],
        colors: [0x211909, 0x392f19, 0x1666d0, 0x2673df, 0x96c0fe],
    },
    Backdrop {
        art: Art::Yshtola,
        expansion: Expansion::Shadowbringers,
        file: "Light_BG_8.jpg",
        size: 479_064,
        sha256: "2dded960ab0e3e3f6dfb3613025a9aa1ad66ec6f3773834326b3b8b200457a85",
        zoom: 1.2,
        focus: 0.2,
        thumb: [215, 30, 220],
        colors: [0x2a0f25, 0x45223e, 0xbf3262, 0xce416e, 0xfa9fb4],
    },
    Backdrop {
        art: Art::Alisaie,
        expansion: Expansion::Endwalker,
        file: "Light_BG_9.jpg",
        size: 860_764,
        sha256: "3265bd3358ade117a44166064f0301225c92d1a74953bbf21a1720d9b5418efd",
        zoom: 1.3,
        focus: 0.05,
        thumb: [170, 10, 200],
        colors: [0x021f22, 0x0f373b, 0xcb2342, 0xda354e, 0xfda0a3],
    },
    Backdrop {
        art: Art::Alphinaud,
        expansion: Expansion::Endwalker,
        file: "Light_BG_10.jpg",
        size: 816_688,
        sha256: "3bfa5306c5b060f7ab133ecf66d9771352964a10800a81b9793e1ac0b8c1e063",
        zoom: 1.15,
        focus: 0.1,
        thumb: [220, 10, 210],
        colors: [0x121834, 0x242d53, 0x445de0, 0x4e69ed, 0xa4bbff],
    },
    Backdrop {
        art: Art::Viper,
        expansion: Expansion::Dawntrail,
        file: "Light_BG_12.jpg",
        size: 795_256,
        sha256: "7bdf2357ebfe2c2612d3f15a60b7bd912f256e8442629683ceddb30248513b7b",
        zoom: 1.0,
        focus: 0.5,
        thumb: [300, 20, 190],
        colors: [0x011f21, 0x05383a, 0xac4f01, 0xbe5802, 0xf7a97c],
    },
    Backdrop {
        art: Art::Graha,
        expansion: Expansion::Dawntrail,
        file: "Light_BG_11.jpg",
        size: 742_750,
        sha256: "6847ebc079bdf3960caf002d26d60e7b91fd91ca46c88de1b1da9a2a8f7b42c2",
        zoom: 1.15,
        focus: 0.2,
        thumb: [235, 35, 190],
        colors: [0x0f2229, 0x1b323a, 0xb4262d, 0xc8333a, 0xffa3a6],
    },
    Backdrop {
        art: Art::Warrior,
        expansion: Expansion::RealmReborn,
        file: "Dark_BG_1.jpg",
        size: 579_041,
        sha256: "fba109d7ebb083dee9beb5b4971dc122e8456b4e8b1e1af8a92f0219380fba1a",
        zoom: 1.35,
        focus: 0.4,
        thumb: [120, 20, 270],
        colors: [0x0f1e1d, 0x213433, 0xc03b00, 0xcf4816, 0xfba58a],
    },
    Backdrop {
        art: Art::BlackMage,
        expansion: Expansion::RealmReborn,
        file: "Dark_BG_2.jpg",
        size: 701_725,
        sha256: "42dbf7cb4f617d74a0d0c19ec570e291741d162bfd693891ea504e9f69ce8841",
        zoom: 1.1,
        focus: 0.4,
        thumb: [215, 30, 250],
        colors: [0x1b1532, 0x302950, 0x8f42d0, 0x9b50df, 0xceacf7],
    },
    Backdrop {
        art: Art::Astrologian,
        expansion: Expansion::Heavensward,
        file: "Dark_BG_3.jpg",
        size: 669_146,
        sha256: "2180c18b53fd2ce61a92fc97c0c09017a18ed3b75817123580f72ff781892546",
        zoom: 1.2,
        focus: 0.4,
        thumb: [190, 60, 240],
        colors: [0x141831, 0x272d50, 0x2e61de, 0x386dec, 0x9dbdff],
    },
    Backdrop {
        art: Art::Dragoon,
        expansion: Expansion::Heavensward,
        file: "Dark_BG_4.jpg",
        size: 619_627,
        sha256: "1d7c31d64f02f4e7b7960d1ec896ee32268fc6c6464a2f99f9871fb02407d77c",
        zoom: 1.3,
        focus: 0.3,
        thumb: [150, 10, 290],
        colors: [0x151a26, 0x293040, 0xcc2727, 0xda3733, 0xfda297],
    },
    Backdrop {
        art: Art::Samurai,
        expansion: Expansion::Stormblood,
        file: "Dark_BG_5.jpg",
        size: 792_815,
        sha256: "6fcf77590facc9c8a0e2c14b826dbcffb71c1bd9809b3861280cdacb1913208d",
        zoom: 1.15,
        focus: 0.2,
        thumb: [235, 15, 180],
        colors: [0x141831, 0x272d50, 0xba3d47, 0xc94b53, 0xfda1a0],
    },
    Backdrop {
        art: Art::Zenos,
        expansion: Expansion::Stormblood,
        file: "Dark_BG_6.jpg",
        size: 1_196_472,
        sha256: "eb620ded589c624258cb224ce6496b40d250692f6a800521518cad60ae43bcc9",
        zoom: 1.2,
        focus: 0.1,
        thumb: [225, 0, 200],
        colors: [0x1c1b16, 0x32302b, 0xbf3a39, 0xcd4745, 0xfda19a],
    },
    Backdrop {
        art: Art::DarkKnight,
        expansion: Expansion::Shadowbringers,
        file: "Dark_BG_7.jpg",
        size: 621_824,
        sha256: "88826c3131774e62ca5c6d8b35e40ce307537b5663371fdbd196127d24c10d2a",
        zoom: 1.2,
        focus: 0.4,
        thumb: [170, 10, 300],
        colors: [0x201234, 0x372553, 0x883ce8, 0x934bf6, 0xc6aefc],
    },
    Backdrop {
        art: Art::Thancred,
        expansion: Expansion::Shadowbringers,
        file: "Dark_BG_8.jpg",
        size: 950_321,
        sha256: "c441f9ad12053dc3625fdd91a469fd43c8083b189a7a0f4290859c017846198b",
        zoom: 1.0,
        focus: 0.5,
        thumb: [275, 80, 220],
        colors: [0x25170c, 0x3e2c1d, 0x036eae, 0x057bc1, 0x80c5ff],
    },
    Backdrop {
        art: Art::Paladin,
        expansion: Expansion::Endwalker,
        file: "Dark_BG_9.jpg",
        size: 652_401,
        sha256: "361e2aad66ce35c76771cfbec50af5ff96ad37f453f8c82b30bc00ed84c7e52b",
        zoom: 1.2,
        focus: 0.6,
        thumb: [240, 40, 180],
        colors: [0x0b1b2f, 0x1c314c, 0x036bc1, 0x0077d6, 0x8dc2fe],
    },
    Backdrop {
        art: Art::Venat,
        expansion: Expansion::Endwalker,
        file: "Dark_BG_10.jpg",
        size: 646_098,
        sha256: "d02d974415a33c3765711d79783c49562593d7496d476b98250ea08960e2a07e",
        zoom: 1.25,
        focus: 0.1,
        thumb: [215, 5, 180],
        colors: [0x101a2d, 0x22304a, 0x0167d0, 0x0173e6, 0x92c1ff],
    },
    Backdrop {
        art: Art::Krile,
        expansion: Expansion::Dawntrail,
        file: "Dark_BG_12.jpg",
        size: 1_707_681,
        sha256: "9172b57d00fc776e8c5feca36a15f94e41cba08fb36c935c970bed15d4fed9e3",
        zoom: 1.3,
        focus: 0.3,
        thumb: [180, 50, 200],
        colors: [0x2b1023, 0x452039, 0xad2a63, 0xc23a75, 0xff9cc6],
    },
    Backdrop {
        art: Art::Erenville,
        expansion: Expansion::Dawntrail,
        file: "Dark_BG_11.jpg",
        size: 797_805,
        sha256: "e66c4548cdf245e0f7b22c8d05dab6a278026be737303742b9a60977e721329b",
        zoom: 1.3,
        focus: 0.05,
        thumb: [165, 5, 200],
        colors: [0x15142e, 0x24234a, 0x6046d6, 0x7159e4, 0xb3a6ff],
    },
];
