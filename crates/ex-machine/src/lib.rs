// Standalone ClassWiz guest machine, cross-checked against CasioEmu (GPL-3.0).

use std::collections::VecDeque;
use std::time::{Duration, Instant};
use u8_cpu::{Bus, Cpu};

mod bcd;
mod flash;
use flash::Flash;
const ES_SIZE: usize = 0x20000;
/// fx-5800P guest: the 128 KiB mask ROM followed by its 512 KiB flash.
const FX5800_SIZE: usize = ES_SIZE + flash::SIZE;
const CN_CW_SIZE: usize = 0x100000;
const CW_SIZE: usize = 0x80000;
const ROM_SIZE: usize = 0x40000;
const RAM_SIZE: usize = 0x90000;
/// Status symbols in LCD order, for the EX and CW series.
pub const INDICATORS: [[&str; 23]; 2] = [
    [
        "S", "A", "M", "STO", "", "Math", "DEG", "RAD", "GRA", "FIX", "SCI", "E", "i", "∠", "",
        "▼", "◀", "▼", "▲", "▶", "", "Ⅱ", "☀",
    ],
    [
        "", "S", "", "Math", "DEG", "RAD", "GRA", "FIX", "SCI", "f(x)", "E", "i", "∠", "▼", "V",
        "g(x)", "◀", "▼", "▲", "▶", "", "Ⅱ", "☀",
    ],
];
const SCREEN_BASE: usize = 0xf800;
const SCREEN_SIZE: usize = 0x800;
const LCD_WIDTH: usize = 192;
const LCD_HEIGHT: usize = 64;
const MAILBOX_WAKE_IRQ_INDEX: usize = 9;
const MAILBOX_WAKE_IRQ_BIT: u16 = 1 << 5;
const TIMER_IRQ_INDEX: usize = 9;
const TIMER_IRQ_BIT: u16 = 1 << 5;
const TIMER_BASE_CLOCK_HZ: u32 = 1_048_576;
const TIMER_TICK_HZ: u32 = 10_000;
const MAILBOX_COMMAND: usize = 0x48e00;
const MAILBOX_KEY_A: usize = 0x48e01;
const MAILBOX_KEY_B: usize = 0x48e02;
const PD_VALUE: u8 = 0;
const EXPECTED_SHA256: [u8; 32] = [
    0xa3, 0xb9, 0x7e, 0x62, 0x5f, 0xeb, 0x4a, 0xd7, 0x2d, 0x19, 0x23, 0xa8, 0x0b, 0xf7, 0x91, 0x8d,
    0xe9, 0xc2, 0x58, 0x83, 0x00, 0xe1, 0xc7, 0x7c, 0x6d, 0xbc, 0xc5, 0xdb, 0xcd, 0xc7, 0xeb, 0x8c,
];

/// Distinct guest images. Several catalog models can share one image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guest {
    Fx5800,
    X82EX,
    La991,
    Es570,
    Es82A,
    VnDesktop,
    X82ARX,
    X82CEX,
    X83GTX,
    X85GTX,
    X97SGX,
    X991CEX,
    X991DEX,
    X991EX,
    XJP700,
    XJP900,
    X530AZ,
    Vn580,
    Cn991C,
    Cn991F,
    CnCw991,
    Cw991,
    Ex991,
    Ex82,
    Cn82,
    Cn991,
    College92,
    XArDesktop,
    XCeDesktop,
    XDeDesktop,
    XSpDesktop,
    XRsDesktop,
    XCollegeB,
    XCollegeOld,
    Ti30xPlus,
    Ti30xPrio,
    Ti30xPro,
}

const IMAGES: &[(Guest, [u8; 32])] = &[
    (
        Guest::Fx5800, // fx-5800P mask ROM and flash
        [
            87, 152, 48, 123, 203, 30, 198, 147, 194, 132, 253, 130, 45, 211, 117, 194, 239, 192,
            148, 83, 72, 199, 40, 25, 24, 154, 92, 132, 126, 212, 12, 74,
        ],
    ),
    (
        Guest::X82EX, // fx-82EX CY-230E
        [
            75, 90, 168, 190, 196, 239, 237, 91, 227, 76, 196, 233, 189, 100, 217, 12, 103, 99, 23,
            203, 192, 114, 11, 62, 62, 168, 255, 244, 13, 91, 84, 48,
        ],
    ),
    (
        Guest::X991DEX, // fx-991DE X CY-251F
        [
            12, 197, 177, 44, 1, 240, 251, 2, 185, 152, 57, 9, 75, 110, 142, 73, 246, 226, 206,
            223, 92, 3, 100, 52, 214, 119, 81, 149, 81, 55, 111, 206,
        ],
    ),
    (
        Guest::CnCw991, // fx-991CW EY-005A
        [
            77, 162, 9, 118, 131, 95, 89, 132, 226, 174, 214, 109, 76, 106, 122, 178, 127, 118, 84,
            203, 63, 218, 74, 141, 95, 88, 201, 92, 198, 147, 82, 187,
        ],
    ),
    (
        Guest::Cw991,
        [
            184, 238, 132, 49, 42, 17, 229, 216, 197, 77, 202, 144, 236, 149, 147, 225, 89, 0, 97,
            61, 131, 123, 139, 1, 233, 52, 221, 29, 24, 233, 14, 160,
        ],
    ),
    (
        Guest::Cw991, // fx-810DE CW
        [
            181, 109, 167, 85, 146, 113, 19, 128, 21, 235, 65, 172, 233, 120, 112, 12, 28, 204,
            145, 38, 133, 209, 248, 123, 146, 185, 218, 156, 253, 219, 51, 31,
        ],
    ),
    (
        Guest::La991,
        [
            83, 97, 161, 154, 127, 113, 120, 5, 206, 116, 71, 137, 128, 136, 196, 215, 100, 4, 54,
            150, 13, 81, 159, 114, 82, 76, 54, 42, 15, 112, 132, 106,
        ],
    ),
    (
        Guest::CnCw991,
        [
            74, 180, 121, 22, 9, 204, 134, 134, 252, 107, 77, 27, 227, 75, 62, 109, 25, 179, 235,
            112, 10, 190, 140, 158, 62, 221, 145, 255, 40, 19, 71, 31,
        ],
    ),
    (
        Guest::CnCw991, // fx-82DE CW
        [
            245, 109, 28, 182, 238, 150, 204, 134, 235, 58, 165, 21, 42, 193, 237, 175, 8, 233, 23,
            131, 140, 253, 153, 43, 154, 23, 49, 85, 194, 98, 245, 51,
        ],
    ),
    (
        Guest::CnCw991, // fx-8200 AU
        [
            12, 184, 119, 70, 11, 4, 215, 109, 186, 60, 202, 112, 250, 107, 32, 50, 61, 108, 80,
            27, 55, 241, 212, 100, 183, 152, 164, 153, 224, 76, 120, 233,
        ],
    ),
    (
        Guest::CnCw991, // fx-9910CW
        [
            191, 229, 240, 231, 166, 13, 182, 17, 74, 247, 94, 69, 164, 54, 112, 254, 123, 55, 77,
            13, 63, 29, 97, 248, 197, 91, 86, 30, 145, 244, 159, 55,
        ],
    ),
    (
        Guest::CnCw991, // fx-JP700CW
        [
            239, 18, 192, 255, 4, 222, 38, 78, 248, 107, 134, 23, 44, 31, 136, 117, 15, 222, 253,
            138, 188, 170, 178, 241, 58, 146, 38, 228, 204, 233, 205, 5,
        ],
    ),
    (
        Guest::CnCw991, // fx-880BTG
        [
            47, 166, 119, 164, 3, 54, 167, 105, 65, 62, 141, 226, 46, 249, 87, 233, 91, 192, 28,
            226, 208, 101, 248, 26, 175, 84, 238, 103, 7, 10, 199, 199,
        ],
    ),
    (
        Guest::CnCw991, // fx-92B Secondaire
        [
            60, 91, 38, 165, 81, 131, 38, 219, 114, 136, 45, 47, 124, 185, 195, 148, 243, 59, 62,
            229, 185, 162, 59, 154, 255, 113, 163, 49, 18, 178, 14, 6,
        ],
    ),
    (
        Guest::CnCw991, // fx-999CN CW
        [
            117, 38, 24, 135, 59, 106, 155, 15, 1, 240, 67, 56, 18, 217, 111, 127, 109, 232, 204,
            38, 199, 145, 52, 75, 70, 168, 179, 126, 141, 178, 219, 160,
        ],
    ),
    (
        Guest::Cw991, // Graph Light
        [
            72, 35, 11, 252, 214, 67, 37, 33, 231, 2, 14, 151, 135, 77, 94, 252, 48, 65, 153, 117,
            53, 23, 37, 60, 108, 220, 198, 186, 101, 109, 129, 151,
        ],
    ),
    (
        Guest::Vn580,
        [
            122, 22, 76, 101, 13, 110, 107, 200, 158, 34, 12, 175, 138, 200, 52, 151, 36, 173, 194,
            2, 30, 89, 100, 157, 66, 138, 218, 230, 181, 9, 226, 103,
        ],
    ),
    (
        Guest::Cn991C,
        [
            139, 107, 100, 48, 249, 104, 88, 168, 179, 231, 101, 121, 110, 45, 111, 52, 11, 199, 7,
            58, 201, 176, 170, 70, 71, 117, 241, 94, 83, 161, 7, 136,
        ],
    ),
    (
        Guest::Cn991F,
        [
            68, 79, 240, 196, 214, 13, 187, 80, 155, 70, 130, 187, 227, 45, 200, 45, 100, 211, 182,
            49, 28, 41, 21, 229, 185, 100, 9, 249, 26, 221, 238, 222,
        ],
    ),
    (
        Guest::Es570,
        [
            26, 27, 87, 95, 19, 11, 63, 164, 199, 154, 89, 136, 129, 24, 31, 90, 19, 126, 219, 69,
            227, 152, 205, 155, 120, 174, 91, 175, 155, 7, 16, 113,
        ],
    ),
    (
        Guest::Es82A,
        [
            171, 88, 232, 76, 142, 162, 101, 184, 31, 185, 237, 169, 165, 144, 238, 14, 60, 53,
            246, 46, 63, 7, 179, 92, 116, 49, 253, 10, 208, 59, 243, 132,
        ],
    ),
    (
        Guest::VnDesktop,
        [
            2, 190, 183, 78, 204, 29, 215, 15, 131, 139, 62, 213, 168, 76, 200, 189, 38, 114, 189,
            239, 134, 199, 166, 145, 232, 47, 109, 241, 79, 246, 253, 191,
        ],
    ),
    (
        Guest::X82ARX,
        [
            249, 33, 86, 47, 82, 250, 250, 108, 200, 250, 52, 106, 242, 67, 10, 38, 251, 151, 3,
            237, 98, 233, 203, 61, 65, 120, 225, 40, 13, 153, 35, 247,
        ],
    ),
    (
        Guest::X82CEX,
        [
            179, 148, 67, 222, 128, 217, 87, 166, 208, 167, 85, 51, 208, 36, 136, 34, 88, 248, 193,
            136, 32, 137, 251, 209, 84, 158, 48, 34, 249, 147, 149, 73,
        ],
    ),
    (
        Guest::X83GTX,
        [
            190, 3, 18, 191, 54, 134, 55, 113, 140, 253, 193, 170, 87, 145, 5, 98, 201, 96, 238,
            227, 173, 163, 88, 143, 189, 4, 73, 131, 105, 165, 128, 3,
        ],
    ),
    (
        Guest::X85GTX,
        [
            193, 191, 27, 219, 38, 137, 244, 219, 203, 168, 70, 131, 50, 223, 48, 222, 133, 16,
            103, 175, 38, 215, 13, 112, 145, 208, 34, 53, 110, 209, 177, 229,
        ],
    ),
    (
        Guest::X97SGX,
        [
            194, 94, 151, 57, 76, 113, 56, 149, 158, 196, 111, 138, 29, 75, 199, 11, 152, 179, 69,
            127, 173, 213, 164, 215, 30, 245, 188, 196, 172, 131, 3, 32,
        ],
    ),
    (
        Guest::X991CEX,
        [
            210, 119, 252, 244, 28, 49, 0, 134, 9, 213, 95, 104, 109, 82, 138, 235, 128, 233, 15,
            90, 183, 180, 13, 79, 198, 123, 90, 84, 185, 87, 211, 99,
        ],
    ),
    (
        Guest::X991DEX,
        [
            13, 50, 227, 73, 65, 132, 26, 63, 175, 74, 145, 169, 132, 162, 3, 35, 132, 226, 96,
            145, 252, 134, 207, 239, 32, 5, 234, 188, 148, 46, 108, 189,
        ],
    ),
    (
        Guest::X991EX,
        [
            251, 104, 72, 83, 44, 4, 164, 242, 0, 177, 61, 240, 90, 213, 95, 67, 238, 55, 1, 140,
            113, 57, 251, 8, 194, 142, 57, 184, 182, 127, 44, 99,
        ],
    ),
    (
        Guest::XJP700,
        [
            45, 107, 247, 134, 125, 43, 254, 102, 175, 91, 29, 87, 26, 58, 131, 186, 9, 188, 244,
            108, 102, 248, 148, 126, 185, 86, 197, 2, 146, 14, 34, 15,
        ],
    ),
    (
        Guest::XJP900,
        [
            248, 153, 4, 66, 194, 110, 73, 161, 131, 134, 216, 169, 127, 227, 177, 54, 67, 12, 64,
            163, 129, 222, 56, 146, 102, 196, 189, 158, 27, 139, 232, 77,
        ],
    ),
    (
        Guest::X530AZ,
        [
            53, 238, 129, 122, 252, 116, 114, 215, 163, 155, 164, 42, 49, 16, 147, 44, 40, 132, 65,
            154, 31, 224, 50, 182, 96, 130, 188, 113, 136, 78, 181, 216,
        ],
    ),
    (Guest::Ex991, EXPECTED_SHA256),
    (
        Guest::Ex82,
        [
            0x1e, 0x85, 0x1d, 0x5b, 0xf5, 0x05, 0x2a, 0x2e, 0xfe, 0x29, 0x64, 0x3b, 0xca, 0x8a,
            0x50, 0xf5, 0x5c, 0xe1, 0x2a, 0x56, 0xf5, 0x26, 0x85, 0xcf, 0x30, 0xd1, 0x9a, 0x88,
            0xdc, 0xdd, 0xf0, 0xcc,
        ],
    ),
    (
        Guest::Cn82,
        [
            0xbb, 0xf3, 0xc5, 0xf8, 0xb6, 0x23, 0x9f, 0x9d, 0x92, 0x0e, 0xa6, 0xf9, 0xcf, 0x0d,
            0xa8, 0xc6, 0x9e, 0x60, 0x48, 0x22, 0xf5, 0xf3, 0x4b, 0x45, 0x76, 0x2c, 0xde, 0x2a,
            0x18, 0x5e, 0x0c, 0xda,
        ],
    ),
    (
        Guest::Cn991,
        [
            0x7b, 0x41, 0x3d, 0x44, 0x49, 0x76, 0x1d, 0x49, 0x8a, 0x0e, 0x67, 0xe2, 0x07, 0xf5,
            0xf6, 0xf4, 0xcb, 0x23, 0x38, 0x09, 0x19, 0x6c, 0xbb, 0x16, 0x6f, 0x12, 0x0d, 0x48,
            0xf9, 0x42, 0x19, 0x4c,
        ],
    ),
    (
        Guest::College92,
        [
            0x48, 0x52, 0xd9, 0x1d, 0x7f, 0x6e, 0xc0, 0x13, 0xde, 0xc5, 0x43, 0x29, 0x33, 0x04,
            0xd7, 0xa8, 0x3f, 0xbf, 0x34, 0x43, 0x73, 0xc5, 0x91, 0x11, 0xd5, 0x59, 0xdc, 0xaf,
            0x31, 0xda, 0x87, 0x24,
        ],
    ),
    (
        Guest::La991, // fx-82LA X / fx-350LA X
        [
            224, 165, 17, 144, 31, 59, 83, 214, 59, 131, 112, 205, 185, 191, 185, 85, 180, 64, 31,
            144, 117, 27, 186, 238, 59, 76, 76, 120, 60, 91, 130, 71,
        ],
    ),
    (
        Guest::La991, // fx-570LA X
        [
            200, 47, 92, 141, 151, 62, 160, 128, 32, 99, 31, 70, 254, 239, 81, 155, 33, 169, 210,
            8, 252, 96, 45, 211, 254, 70, 68, 120, 89, 73, 137, 17,
        ],
    ),
    (
        Guest::XArDesktop, // fx-95AR X
        [
            216, 136, 207, 166, 129, 145, 89, 6, 212, 47, 168, 74, 0, 223, 138, 251, 241, 236, 252,
            116, 241, 146, 97, 78, 118, 233, 212, 102, 63, 212, 103, 110,
        ],
    ),
    (
        Guest::XArDesktop, // fx-570AR X / fx-991AR X
        [
            234, 182, 39, 245, 107, 44, 77, 88, 41, 36, 43, 147, 126, 5, 97, 127, 100, 3, 193, 242,
            175, 91, 225, 204, 208, 64, 218, 0, 116, 183, 20, 119,
        ],
    ),
    (
        Guest::XCeDesktop, // fx-85CE X / fx-350CE X
        [
            14, 124, 202, 104, 18, 197, 194, 228, 230, 201, 207, 147, 41, 146, 70, 223, 251, 124,
            177, 252, 29, 75, 219, 158, 8, 203, 29, 100, 16, 244, 68, 254,
        ],
    ),
    (
        Guest::XDeDesktop, // fx-82DE X / fx-85DE X
        [
            38, 177, 92, 28, 147, 101, 103, 93, 110, 10, 69, 240, 201, 21, 99, 198, 26, 238, 154,
            39, 51, 42, 81, 159, 24, 231, 185, 247, 171, 166, 20, 16,
        ],
    ),
    (
        Guest::XDeDesktop, // fx-87DE X
        [
            131, 161, 205, 130, 211, 8, 163, 253, 40, 139, 15, 179, 82, 98, 111, 130, 107, 63, 28,
            115, 37, 93, 228, 18, 175, 160, 96, 102, 103, 103, 101, 189,
        ],
    ),
    (
        Guest::XSpDesktop, // fx-82/85/350SP X / X II
        [
            103, 40, 94, 20, 54, 224, 177, 81, 229, 176, 157, 88, 65, 137, 165, 125, 89, 212, 180,
            195, 74, 133, 221, 44, 13, 27, 97, 24, 0, 17, 25, 196,
        ],
    ),
    (
        Guest::XSpDesktop, // fx-570/991SP X / X II
        [
            23, 38, 253, 172, 106, 216, 133, 201, 96, 76, 250, 118, 18, 160, 63, 99, 102, 132, 177,
            188, 95, 147, 224, 215, 61, 27, 58, 149, 144, 85, 97, 61,
        ],
    ),
    (
        Guest::XRsDesktop, // fx-991RS X
        [
            187, 163, 222, 84, 203, 91, 186, 34, 234, 250, 128, 36, 84, 213, 34, 134, 54, 75, 138,
            185, 28, 12, 6, 122, 252, 241, 153, 242, 104, 99, 40, 8,
        ],
    ),
    (
        Guest::XCollegeB, // fx-92B Spéciale Collège
        [
            157, 169, 52, 254, 17, 2, 90, 66, 56, 45, 63, 122, 238, 31, 222, 184, 38, 38, 0, 92,
            135, 207, 81, 87, 143, 211, 72, 83, 117, 19, 20, 121,
        ],
    ),
    (
        Guest::XCollegeOld, // fx-92 Spéciale Collège
        [
            217, 202, 188, 151, 228, 128, 59, 33, 138, 36, 115, 88, 238, 156, 83, 220, 16, 221,
            107, 144, 177, 94, 16, 220, 98, 223, 232, 89, 54, 84, 222, 151,
        ],
    ),
    (
        Guest::Ti30xPlus,
        [
            98, 77, 182, 135, 38, 172, 81, 64, 128, 180, 231, 79, 19, 200, 104, 174, 102, 153, 227,
            110, 240, 104, 26, 102, 48, 164, 38, 35, 240, 170, 122, 216,
        ],
    ),
    (
        Guest::Ti30xPrio,
        [
            88, 59, 167, 103, 204, 80, 80, 19, 68, 77, 231, 120, 107, 207, 75, 3, 105, 146, 236,
            139, 125, 126, 110, 48, 215, 28, 28, 123, 119, 26, 44, 76,
        ],
    ),
    (
        Guest::Ti30xPro,
        [
            207, 61, 222, 189, 117, 82, 6, 230, 72, 200, 117, 6, 51, 20, 68, 219, 98, 153, 20, 118,
            152, 50, 231, 134, 182, 245, 120, 175, 95, 66, 61, 32,
        ],
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunMode {
    Run,
    Halt,
    Stop,
}

struct Timer {
    interval: u16,
    counter: u16,
    control: u8,
    unknown_f024: u8,
    divider_phase: u32,
    raise_required: bool,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            interval: 1,
            counter: 0,
            control: 0,
            unknown_f024: 0,
            divider_phase: 0,
            raise_required: false,
        }
    }
}

impl Timer {
    fn reset(&mut self) {
        self.counter = 0;
        self.control = 0;
        self.divider_phase = 0;
        self.raise_required = false;
    }

    fn tick(&mut self, interrupt_enabled: bool, interrupt_pending: bool) -> bool {
        // The CPU API advances one instruction per step and exposes no cycle count.
        // Treat each machine step as one base-clock tick for the peripheral divider.
        self.divider_phase += TIMER_TICK_HZ;
        if self.divider_phase >= TIMER_BASE_CLOCK_HZ {
            self.divider_phase -= TIMER_BASE_CLOCK_HZ;
            if self.control & 1 != 0 {
                if self.counter == self.interval.max(1) {
                    self.counter = 0;
                    if interrupt_enabled {
                        self.raise_required = true;
                    }
                }
                self.counter = self.counter.wrapping_add(1);
            }
        }

        self.raise_required && interrupt_enabled && !interrupt_pending
    }
}

pub struct Machine {
    cpu: Cpu,
    rom: Vec<u8>,
    flash: Option<Flash>,
    ram: Vec<u8>,
    screen: Vec<u8>,
    lcd: Vec<u8>,
    interrupt_enable: u16,
    interrupt_pending: u16,
    active_interrupts: [bool; 64],
    timer: Timer,
    deadline: Option<Instant>,
    key_queue: VecDeque<(u8, u8)>,
    physical: bool,
    scan_ticks: u32,
    run_mode: RunMode,
    stpacp: u8,
    stpacp_last: u8,
    stop_acceptor_enabled: bool,
    screen_mode: u8,
    screen_range: u8,
    screen_contrast: u8,
    ti: bool,
    ti_key: u8,
    ti_wait: bool,
    ti_steps: u32,
    ti_lcd_addr: u16,
}

impl Machine {
    pub fn new(rom: &[u8]) -> Result<Self, String> {
        Self::for_guest(Guest::Ex991, rom)
    }

    pub fn for_guest(expected: Guest, rom: &[u8]) -> Result<Self, String> {
        let (guest, machine) = Self::from_image(rom)?;
        if guest != expected {
            return Err(format!(
                "Guest SHA-256 matches {guest:?}, expected {expected:?}"
            ));
        }
        Ok(machine)
    }

    pub fn from_image(rom: &[u8]) -> Result<(Guest, Self), String> {
        if !matches!(
            rom.len(),
            ES_SIZE | ROM_SIZE | CW_SIZE | FX5800_SIZE | CN_CW_SIZE
        ) {
            return Err(format!(
                "expected a 131072, 262144, 524288, 655360 or 1048576 byte guest image, got {} bytes",
                rom.len()
            ));
        }
        let digest = sha256(rom);
        let &(guest, _) = IMAGES
            .iter()
            .find(|(_, pin)| *pin == digest)
            .ok_or("guest image SHA-256 does not match any supported image")?;
        let mut machine = Self::initialize(rom);
        machine.ti = matches!(guest, Guest::Ti30xPlus | Guest::Ti30xPrio | Guest::Ti30xPro);
        machine.physical = matches!(
            guest,
            Guest::Fx5800
                | Guest::X82EX
                | Guest::Es570
                | Guest::Es82A
                | Guest::CnCw991
                | Guest::Vn580
                | Guest::X82ARX
                | Guest::X82CEX
                | Guest::X85GTX
                | Guest::X97SGX
                | Guest::X991CEX
                | Guest::X991DEX
                | Guest::X991EX
                | Guest::XJP700
                | Guest::XJP900
                | Guest::X530AZ
                | Guest::Cn991C
                | Guest::Cn991F
                | Guest::XCollegeOld
        );
        if matches!(guest, Guest::Cw991 | Guest::CnCw991) {
            // Initialize battery RAM in the guest, then warm boot with English selected.
            machine.boot_to_input()?;
            machine.ram[0x91bb] = 0;
            machine.reset();
            machine.boot_to_input()?;
        } else if machine.physical {
            machine.boot_to_input()?;
        }
        Ok((guest, machine))
    }

    fn boot_to_input(&mut self) -> Result<(), String> {
        for _ in 0..600 {
            self.run(10_000)?;
            // The physical ROM switches from splash polling to a periodic keyboard wait.
            let ready = if self.physical {
                self.run_mode == RunMode::Stop
                    && self.timer.interval
                        == if self.rom.len() == ES_SIZE {
                            4762
                        } else {
                            1000
                        }
                    && self.ram[0xf042] == 0xff
            } else {
                self.ram[MAILBOX_COMMAND] == 1
            };
            if ready {
                return Ok(());
            }
        }
        Err("ClassWiz did not reach the input loop".into())
    }

    fn initialize(image: &[u8]) -> Self {
        let (rom, flash) = match image.len() {
            FX5800_SIZE => (&image[..ES_SIZE], Some(Flash::new(&image[ES_SIZE..]))),
            _ => (image, None),
        };
        let mut machine = Self {
            cpu: Cpu::default(),
            rom: rom.to_vec(),
            flash,
            ram: vec![0; RAM_SIZE],
            screen: vec![0; SCREEN_SIZE],
            lcd: vec![
                0;
                if rom.len() == ES_SIZE {
                    96 * 32
                } else {
                    LCD_WIDTH * LCD_HEIGHT
                }
            ],
            interrupt_enable: 0,
            interrupt_pending: 0,
            active_interrupts: [false; 64],
            timer: Timer::default(),
            deadline: None,
            key_queue: VecDeque::new(),
            physical: false,
            scan_ticks: 0,
            run_mode: RunMode::Run,
            stpacp: 0,
            stpacp_last: 0,
            stop_acceptor_enabled: false,
            screen_mode: 0,
            screen_range: 0,
            screen_contrast: 0,
            ti: false,
            ti_key: 0,
            ti_wait: false,
            ti_steps: 0,
            ti_lcd_addr: 0xe708,
        };
        machine.reset();
        machine
    }

    pub fn run(&mut self, steps: usize) -> Result<(), String> {
        self.run_steps(steps, None)
    }

    /// Run until the instruction budget runs out or the desktop host must wait.
    /// Whether the guest only waits for a key or its timer.
    pub fn idle(&self) -> bool {
        self.run_mode != RunMode::Run && self.key_queue.is_empty()
    }

    pub fn run_at(&mut self, steps: usize, now: Instant) -> Result<(), String> {
        self.run_steps(steps, Some(now))
    }

    fn run_steps(&mut self, steps: usize, now: Option<Instant>) -> Result<(), String> {
        let physical = self.physical;
        for _ in 0..steps {
            if self.ti {
                if self.ti_wait {
                    if self.ti_key == 0 {
                        break;
                    }
                    self.ti_wait = false;
                }
                if self.run_mode == RunMode::Stop {
                    if self.ti_key == 0 {
                        break;
                    }
                    self.run_mode = RunMode::Run;
                }
                self.ti_steps = self.ti_steps.wrapping_add(1);
                // The LTB counter (0xF060) advances at 128 Hz; scale from CPU steps.
                if self.ti_steps & 1023 == 0 {
                    self.ram[0xf060] = self.ram[0xf060].wrapping_add(1);
                }
                self.step_cpu()?;
                continue;
            }
            if physical {
                self.scan_keyboard();
            } else if self.run_mode == RunMode::Stop && now.is_some_and(|time| self.waiting(time)) {
                break;
            }
            let timer_raise_succeeded = self.tick_timer();
            if self.run_mode == RunMode::Stop {
                if !physical {
                    self.dispatch_mailbox();
                } else if self.active_interrupts[5]
                    || timer_raise_succeeded
                    || self.interrupt_pending != 0
                {
                    self.run_mode = RunMode::Run;
                }
            }
            self.accept_interrupt();
            if timer_raise_succeeded && self.interrupt_pending & TIMER_IRQ_BIT != 0 {
                self.timer.raise_required = false;
            }
            if self.run_mode == RunMode::Run {
                self.step_cpu()?;
            }
        }
        if physical || self.ti {
            self.copy_screen_to_lcd();
        }
        Ok(())
    }

    fn scan_keyboard(&mut self) {
        // Keep short UI taps visible through the physical guest's debounce and release scans.
        const PRESS: u32 = TIMER_BASE_CLOCK_HZ / 16;
        let mut rows = 0;
        // The fx-5800P drives its columns active low through F044.
        let columns = if self.flash.is_some() {
            !self.ram[0xf044]
        } else {
            self.ram[0xf046]
        };
        if let Some(&(ki, ko)) = self.key_queue.front() {
            // Start a tap only when the guest is listening for this row and column.
            if self.scan_ticks == 0
                && (self.run_mode != RunMode::Stop
                    || self.ram[0xf042] & ki == 0
                    || columns & ko == 0)
            {
                return;
            }
            if self.scan_ticks < PRESS && columns & ko != 0 {
                rows = ki;
            }
            self.scan_ticks += 1;
            if self.scan_ticks == PRESS * 2 {
                self.key_queue.pop_front();
                self.scan_ticks = 0;
            }
        }
        if rows & self.ram[0xf042] & self.ram[0xf040] != 0 && self.interrupt_enabled(5) {
            self.active_interrupts[5] = true;
        }
        self.ram[0xf040] = !rows;
    }

    pub fn pc(&self) -> u32 {
        self.cpu.pc()
    }

    pub fn key(&mut self, code: u16, down: bool) {
        if self.ti {
            // TI MathPrint keys use the emulator button code (kiko) directly.
            if down {
                self.ti_key = code as u8;
                self.run_mode = RunMode::Run;
            }
            return;
        }
        let (a, b) = ((code >> 8) as u8, code as u8);
        if (a, b) == (0, 0) {
            if down {
                self.reset();
            }
            return;
        }

        if down {
            self.key_queue.push_back((a, b));
        }
    }

    pub fn reset(&mut self) {
        self.interrupt_enable = 0;
        self.interrupt_pending = 0;
        self.active_interrupts.fill(false);
        self.timer.reset();
        self.deadline = None;
        self.key_queue.clear();
        self.scan_ticks = 0;
        self.run_mode = RunMode::Run;
        self.stpacp = 0;
        self.stpacp_last = 0;
        self.stop_acceptor_enabled = false;
        if self.ti {
            self.ram.fill(0);
            self.ti_key = 0;
            self.ti_wait = false;
            self.ti_steps = 0;
            self.ti_lcd_addr = 0xe708;
        }
        if self.rom.len() >= CW_SIZE {
            self.ram[0xf400..0xf500].fill(0);
            self.ram[0xf402] = 6;
        }
        self.ram[0x48e00..0x48e03].fill(0);
        self.cpu.reset(&mut MachineBus::new(
            self.ti,
            self.physical,
            &self.rom,
            &mut self.flash,
            &mut self.ram,
            &mut self.screen,
            &mut self.interrupt_enable,
            &mut self.interrupt_pending,
            &mut self.timer,
            &mut self.run_mode,
            &mut self.stpacp,
            &mut self.stpacp_last,
            &mut self.stop_acceptor_enabled,
            &mut self.screen_mode,
            &mut self.screen_range,
            &mut self.screen_contrast,
        ));
        self.copy_screen_to_lcd();
    }

    /// Status symbols occupy bit zero of each byte in the first LCD row.
    pub fn indicators(&self) -> impl Iterator<Item = (usize, &'static str)> + '_ {
        let cw = self.rom.len() >= CW_SIZE;
        INDICATORS[usize::from(cw)].into_iter().enumerate().filter(move |&(i, label)| {
            let second = if cw { self.ram[0x89000 + i] } else { 0 };
            !label.is_empty() && (self.screen[i] | second) & 1 != 0
        })
    }

    pub fn lcd(&self) -> &[u8] {
        &self.lcd
    }

    fn step_cpu(&mut self) -> Result<(), String> {
        if self.ti {
            let base = ((self.cpu.csr as usize) << 16) | ((self.cpu.pc & 0xfffe) as usize);
            let lo = self.rom.get(base).copied().unwrap_or(0);
            let hi = self.rom.get(base + 1).copied().unwrap_or(0);
            let word = u16::from_le_bytes([lo, hi]);
            if word & 0xff00 == 0xe500 {
                let index = (word & 0xff) as u8;
                let er0 = u16::from(self.cpu.r[0]) | (u16::from(self.cpu.r[1]) << 8);
                match index {
                    1 => self.ti_lcd_addr = er0,
                    2 => {
                        if self.ti_key == 0 {
                            self.ti_wait = true;
                            return Ok(());
                        }
                        self.cpu.r[0] = self.ti_key;
                        self.cpu.r[1] = 0;
                        self.ti_key = 0;
                    }
                    _ => {
                        self.cpu.r[0] = 0;
                        self.cpu.r[1] = 0;
                    }
                }
                self.cpu.pc = self.cpu.pc.wrapping_add(2) & 0xfffe;
                return Ok(());
            }
        }
        self.cpu.step(&mut MachineBus::new(
            self.ti,
            self.physical,
            &self.rom,
            &mut self.flash,
            &mut self.ram,
            &mut self.screen,
            &mut self.interrupt_enable,
            &mut self.interrupt_pending,
            &mut self.timer,
            &mut self.run_mode,
            &mut self.stpacp,
            &mut self.stpacp_last,
            &mut self.stop_acceptor_enabled,
            &mut self.screen_mode,
            &mut self.screen_range,
            &mut self.screen_contrast,
        ))
    }

    fn waiting(&mut self, now: Instant) -> bool {
        let delay = match self.ram[MAILBOX_COMMAND] {
            1 if self.key_queue.is_empty() => {
                if self.deadline.is_none() {
                    self.copy_screen_to_lcd();
                }
                36 * 15
            }
            1..=8 => return false,
            // CDF40 passes truncated milliseconds to Sleep, with a special zero case.
            _ => match self.timer.interval {
                0 => 1,
                ticks => u64::from(ticks) / 8,
            },
        };
        now < *self
            .deadline
            .get_or_insert(now + Duration::from_millis(delay))
    }

    fn dispatch_mailbox(&mut self) {
        let command = self.ram[MAILBOX_COMMAND];
        match command {
            1 => {
                if self.deadline.is_none() {
                    self.copy_screen_to_lcd();
                }
                let (a, b) = self.key_queue.pop_front().unwrap_or((0, 0));
                self.ram[MAILBOX_KEY_A] = a;
                self.ram[MAILBOX_KEY_B] = b;
            }
            2 => {
                self.copy_screen_to_lcd();
                self.ram[MAILBOX_COMMAND] = u8::from(self.take_ac_key());
            }
            8 => {
                self.ram[MAILBOX_COMMAND] = u8::from(self.take_ac_key());
            }
            4 => self.copy_screen_to_lcd(),
            3 | 5 | 6 | 7 => {}
            _ => {
                self.ram[MAILBOX_KEY_A] = 0;
                self.ram[MAILBOX_KEY_B] = 0;
            }
        }

        self.deadline = None;
        self.interrupt_pending |= MAILBOX_WAKE_IRQ_BIT;
        self.active_interrupts[MAILBOX_WAKE_IRQ_INDEX] = true;
        self.run_mode = RunMode::Run;
    }

    fn take_ac_key(&mut self) -> bool {
        if self.key_queue.front() == Some(&(4, 16)) {
            self.key_queue.pop_front();
            true
        } else {
            false
        }
    }

    fn accept_interrupt(&mut self) {
        let Some(index) = self.active_interrupts[5..]
            .iter()
            .position(|active| *active)
            .map(|offset| offset + 5)
        else {
            return;
        };

        if self.run_mode == RunMode::Stop || self.cpu.elevel() > 1 {
            return;
        }

        self.active_interrupts[index] = false;
        let bit = 1u16 << (index - 4);
        if self.interrupt_enabled(index) {
            self.interrupt_pending |= bit;
            if self.cpu.mie() {
                self.raise(index as u8);
            }
        }
        if self.run_mode == RunMode::Halt {
            self.run_mode = RunMode::Run;
        }
    }

    fn tick_timer(&mut self) -> bool {
        let succeeded = self.timer.tick(
            self.interrupt_enabled(TIMER_IRQ_INDEX),
            self.interrupt_pending & TIMER_IRQ_BIT != 0,
        );
        if succeeded {
            self.active_interrupts[TIMER_IRQ_INDEX] = true;
        }
        succeeded
    }

    fn interrupt_enabled(&self, index: usize) -> bool {
        (4..17).contains(&index) && self.interrupt_enable & (1 << (index - 4)) != 0
    }

    fn raise(&mut self, index: u8) {
        self.cpu.raise(
            &mut MachineBus::new(
                self.ti,
                self.physical,
                &self.rom,
                &mut self.flash,
                &mut self.ram,
                &mut self.screen,
                &mut self.interrupt_enable,
                &mut self.interrupt_pending,
                &mut self.timer,
                &mut self.run_mode,
                &mut self.stpacp,
                &mut self.stpacp_last,
                &mut self.stop_acceptor_enabled,
                &mut self.screen_mode,
                &mut self.screen_range,
                &mut self.screen_contrast,
            ),
            1,
            index,
        );
    }

    fn copy_screen_to_lcd(&mut self) {
        if self.ti {
            self.lcd.fill(0);
            let addr = self.ti_lcd_addr as usize;
            for ix in 0..192usize {
                for iy in 0..64usize {
                    let i = (ix << 6) | iy;
                    let byte = self.ram.get(addr + (i >> 3)).copied().unwrap_or(0);
                    if byte & (1 << (i & 7)) != 0 {
                        self.lcd[iy * 192 + ix] = 255;
                    }
                }
            }
            return;
        }
        if self.rom.len() == ES_SIZE {
            // Row zero carries the same segment bits as the desktop PLUS guests.
            for (row, bytes) in self
                .lcd
                .as_chunks_mut::<96>()
                .0
                .iter_mut()
                .zip(self.screen.as_chunks::<16>().0)
            {
                for (i, pixel) in row.iter_mut().enumerate() {
                    *pixel = 255 * u8::from(bytes[i / 8] & (128 >> (i % 8)) != 0);
                }
            }
            return;
        }
        self.lcd.fill(0);
        for y in 0..63 {
            let base = 32 + y * 32;
            let row = y * LCD_WIDTH;
            for byte_index in 0..24 {
                let byte = self.screen[base + byte_index];
                let cw = self.rom.len() >= CW_SIZE;
                let second = if cw {
                    self.ram[0x89000 + base + byte_index]
                } else {
                    byte
                };
                for bit in 0..8 {
                    let mask = 0x80 >> bit;
                    self.lcd[row + byte_index * 8 + bit] =
                        85 * u8::from(byte & mask != 0) + 170 * u8::from(second & mask != 0);
                }
            }
        }
    }
}

struct MachineBus<'a> {
    ti: bool,
    physical: bool,
    rom: &'a [u8],
    flash: &'a mut Option<Flash>,
    ram: &'a mut [u8],
    screen: &'a mut [u8],
    interrupt_enable: &'a mut u16,
    interrupt_pending: &'a mut u16,
    timer: &'a mut Timer,
    run_mode: &'a mut RunMode,
    stpacp: &'a mut u8,
    stpacp_last: &'a mut u8,
    stop_acceptor_enabled: &'a mut bool,
    screen_mode: &'a mut u8,
    screen_range: &'a mut u8,
    screen_contrast: &'a mut u8,
}

impl<'a> MachineBus<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        ti: bool,
        physical: bool,
        rom: &'a [u8],
        flash: &'a mut Option<Flash>,
        ram: &'a mut [u8],
        screen: &'a mut [u8],
        interrupt_enable: &'a mut u16,
        interrupt_pending: &'a mut u16,
        timer: &'a mut Timer,
        run_mode: &'a mut RunMode,
        stpacp: &'a mut u8,
        stpacp_last: &'a mut u8,
        stop_acceptor_enabled: &'a mut bool,
        screen_mode: &'a mut u8,
        screen_range: &'a mut u8,
        screen_contrast: &'a mut u8,
    ) -> Self {
        Self {
            ti,
            physical,
            rom,
            flash,
            ram,
            screen,
            interrupt_enable,
            interrupt_pending,
            timer,
            run_mode,
            stpacp,
            stpacp_last,
            stop_acceptor_enabled,
            screen_mode,
            screen_range,
            screen_contrast,
        }
    }

    fn ti_rom_data(&self, address: u32) -> Option<u8> {
        match address {
            0..=0xafff | 0x10000..=0x3ffff => self.rom.get(address as usize).copied(),
            0x80000..=0x8ffff => self.rom.get((address & 0xffff) as usize).copied(),
            _ => None,
        }
    }

    fn rom_data(&self, address: u32) -> Option<u8> {
        if self.rom.len() >= CW_SIZE {
            return match address {
                0..=0x8fff | 0x10000..=0xfffff => self.rom.get(address as usize).copied(),
                _ => None,
            };
        }
        if self.rom.len() == ES_SIZE {
            return match address {
                0..=0x7fff | 0x10000..=0x1ffff => Some(self.rom[address as usize]),
                0x80000..=0x8ffff if self.flash.is_none() => {
                    Some(self.rom[address as usize - 0x80000])
                }
                _ => None,
            };
        }
        let offset = match address {
            0x00000..=0x0cfff => address as usize,
            0x10000..=0x3ffff => address as usize,
            0x50000..=0x5ffff => (address - 0x50000) as usize,
            _ => return None,
        };
        self.rom.get(offset).copied()
    }

    fn ram_index(&self, address: u32) -> Option<usize> {
        if self.rom.len() >= CW_SIZE {
            return match address {
                0x88e00..=0x88e02 => Some(address as usize - 0x40000),
                0x9000..=0xffff | 0x80000..=0x8ffff => Some(address as usize),
                _ => None,
            };
        }
        if self.rom.len() == ES_SIZE {
            let banked = self.flash.is_some() && (0x40000..=0x47fff).contains(&address);
            return (banked || (0x8000..=0xffff).contains(&address)).then_some(address as usize);
        }
        (0xd000..0x90000)
            .contains(&(address as usize))
            .then_some(address as usize)
    }

    /// Hardware CW guests bank both LCD planes through F037 bit 2.
    fn second_plane(&self) -> bool {
        self.physical && self.rom.len() >= CW_SIZE && self.ram[0xf037] & 4 != 0
    }

    fn visible_byte(&self, index: usize) -> bool {
        if self.rom.len() == ES_SIZE {
            index < 512 && index % 16 < 12
        } else {
            index % 32 < 24
        }
    }
    fn screen_index(address: u32) -> Option<usize> {
        (SCREEN_BASE as u32..(SCREEN_BASE + SCREEN_SIZE) as u32)
            .contains(&address)
            .then(|| address as usize - SCREEN_BASE)
    }

    fn byte_of(value: u16, index: u32) -> u8 {
        (value >> (index * 8)) as u8
    }
}

impl Bus for MachineBus<'_> {
    fn read_code(&mut self, addr: u32) -> u8 {
        if let (0x80000..=0xfffff, Some(flash)) = (addr, &self.flash) {
            return flash.code(addr);
        }
        self.rom.get(addr as usize).copied().unwrap_or(0)
    }

    fn read_data(&mut self, addr: u32) -> u8 {
        if self.ti {
            match addr {
                0xf00e => return self.ram[0xf00e] | 1,
                // Bit 0 is a self-clearing handshake flag on TI hardware.
                0xf901 => return self.ram[0xf901] & !1,
                _ => {}
            }
            if let Some(value) = self.ti_rom_data(addr) {
                return value;
            }
            if (0xb000..=0xffff).contains(&addr) {
                return self.ram[addr as usize];
            }
            return 0;
        }
        if let Some(value) = self.rom_data(addr) {
            return value;
        }
        if let Some(flash) = self.flash.as_mut() {
            match addr {
                0x80000..=0xfffff => return flash.read(addr),
                // CasioEmuMsvc returns all ones just past the flash.
                0x100000 => return 0xff,
                _ => {}
            }
        }
        match addr {
            0xf008 => *self.stpacp,
            0xf009 => 0,
            0xf010..=0xf011 => Self::byte_of(*self.interrupt_enable, addr - 0xf010),
            0xf014..=0xf015 => Self::byte_of(*self.interrupt_pending, addr - 0xf014),
            0xf020..=0xf021 => Self::byte_of(self.timer.interval, addr - 0xf020),
            0xf022..=0xf023 => Self::byte_of(self.timer.counter, addr - 0xf022),
            0xf024 => self.timer.unknown_f024,
            0xf025 => self.timer.control,
            0xf030 => *self.screen_range,
            0xf031 => *self.screen_mode,
            0xf032 => *self.screen_contrast,
            // Port 0 bit 2 is the fx-5800P supply input; the guest powers off when it reads low.
            0xf046 if self.flash.is_some() => self.ram[0xf046] & 3 | 4,
            0xf040..=0xf047 if self.physical => self.ram[addr as usize],
            0xf040 => 0xff,
            0xf042 => 0,
            0xf044..=0xf047 => 0,
            0xf050 => PD_VALUE,
            _ => {
                if let Some(index) = Self::screen_index(addr) {
                    if !self.visible_byte(index) {
                        return 0;
                    }
                    if self.second_plane() {
                        return self.ram[0x89000 + index];
                    }
                    return self.screen[index];
                }
                self.ram_index(addr)
                    .and_then(|index| self.ram.get(index).copied())
                    .unwrap_or(0)
            }
        }
    }

    fn write_data(&mut self, addr: u32, value: u8) {
        if self.ti {
            if (0xb000..=0xffff).contains(&addr) {
                self.ram[addr as usize] = value;
                if addr == 0xf901 {
                    self.ram[0x7901] = value ^ 1;
                }
                if addr == 0xf009 && value & 3 != 0 {
                    *self.run_mode = RunMode::Stop;
                }
            }
            return;
        }
        if self.rom.len() >= CW_SIZE && (0xf400..=0xf415).contains(&addr) {
            bcd::write(self.ram, addr as usize, value);
            return;
        }
        if self.rom_data(addr).is_some() {
            return;
        }
        if let (0x80000..=0xfffff, Some(flash)) = (addr, self.flash.as_mut()) {
            flash.write(addr, value);
            return;
        }
        match addr {
            0xf008 => {
                *self.stpacp = value;
                if value & 0xf0 == 0xa0 && *self.stpacp_last & 0xf0 == 0x50 {
                    *self.stop_acceptor_enabled = true;
                }
                *self.stpacp_last = value;
            }
            0xf009 => {
                if value & 1 != 0 {
                    *self.run_mode = RunMode::Halt;
                } else if value & 2 != 0 && *self.stop_acceptor_enabled {
                    *self.stop_acceptor_enabled = false;
                    *self.run_mode = RunMode::Stop;
                }
            }
            0xf010..=0xf011 => {
                let shift = (addr - 0xf010) * 8;
                *self.interrupt_enable &= !(0xff << shift);
                *self.interrupt_enable |= (value as u16) << shift;
                *self.interrupt_enable &= 0x1fff;
            }
            0xf014..=0xf015 => {
                let shift = (addr - 0xf014) * 8;
                *self.interrupt_pending &= !(0xff << shift);
                *self.interrupt_pending |= (value as u16) << shift;
                *self.interrupt_pending &= 0x1fff;
            }
            0xf020..=0xf021 => {
                let shift = (addr - 0xf020) * 8;
                self.timer.interval &= !(0xff << shift);
                self.timer.interval |= (value as u16) << shift;
            }
            0xf022..=0xf023 => self.timer.counter = 0,
            0xf024 => self.timer.unknown_f024 = value,
            0xf025 => self.timer.control = value & 1,
            0xf030 => *self.screen_range = value & 7,
            0xf031 => *self.screen_mode = value & 7,
            0xf032 => *self.screen_contrast = value & 0x1f,
            0xf042 | 0xf044..=0xf047 if self.physical => self.ram[addr as usize] = value,
            0xf040 | 0xf042 | 0xf044..=0xf047 | 0xf050 => {}
            _ => {
                if let Some(index) = Self::screen_index(addr) {
                    if self.visible_byte(index) {
                        if self.second_plane() {
                            self.ram[0x89000 + index] = value;
                        } else {
                            self.screen[index] = value;
                        }
                    }
                    return;
                }
                if let Some(index) = self.ram_index(addr) {
                    self.ram[index] = value;
                }
            }
        }
    }
}

fn sha256(input: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let padded_len = (input.len() + 9).div_ceil(64) * 64;
    let mut padded = vec![0; padded_len];
    padded[..input.len()].copy_from_slice(input);
    padded[input.len()] = 0x80;
    padded[padded_len - 8..].copy_from_slice(&bit_len.to_be_bytes());

    let (chunks, remainder) = padded.as_chunks::<64>();
    debug_assert!(remainder.is_empty());
    for chunk in chunks {
        let mut w = [0u32; 64];
        for (i, bytes) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*bytes);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut x] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choice = (e & f) ^ (!e & g);
            let t1 = x
                .wrapping_add(s1)
                .wrapping_add(choice)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(majority);
            [a, b, c, d, e, f, g, x] = [t1.wrapping_add(t2), a, b, c, d.wrapping_add(t1), e, f, g];
        }
        for (dst, src) in h.iter_mut().zip([a, b, c, d, e, f, g, x]) {
            *dst = dst.wrapping_add(src);
        }
    }
    let mut digest = [0; 32];
    for (i, word) in h.iter().enumerate() {
        digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    digest
}

state::state!(enum RunMode { Run, Halt, Stop });
state::state!(Timer { interval, counter, control, unknown_f024, divider_phase, raise_required });
// The deadline is in host time, and is set again as soon as it is needed.
state::state!(Machine {
    cpu, flash, ram, screen, lcd, interrupt_enable, interrupt_pending, active_interrupts, timer,
    key_queue, scan_ticks, run_mode, stpacp, stpacp_last, stop_acceptor_enabled, screen_mode,
    screen_range, screen_contrast, ti_key, ti_wait, ti_steps, ti_lcd_addr,
} skip { rom, deadline, physical, ti });

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, fs, path::PathBuf};

    const KEY_WAIT_LIMIT: usize = 20_000_000;
    const SETTLE_TICKS: usize = 1_048_576 / 10;

    fn fixture() -> Vec<u8> {
        fs::read(PathBuf::from("../../roms/fx-991ex/guest.bin"))
            .expect("guest image; set working directory to ex-machine")
    }

    fn run_until_key_consumed(machine: &mut Machine) {
        for _ in 0..KEY_WAIT_LIMIT {
            if machine.key_queue.is_empty() {
                return;
            }
            machine.run(1).expect("run until guest consumes key");
        }
        panic!("guest did not consume key at PC 0x{:06x}", machine.pc());
    }

    fn dump_lcd(lcd: &[u8], label: &str) {
        println!("\n--- LCD {label} ---");
        let Some(first) = lcd.iter().position(|pixel| *pixel != 0) else {
            println!("(blank)");
            return;
        };
        let last = lcd.iter().rposition(|pixel| *pixel != 0).unwrap();
        let x_min = lcd
            .iter()
            .enumerate()
            .filter(|(_, pixel)| **pixel != 0)
            .map(|(index, _)| index % LCD_WIDTH)
            .min()
            .unwrap();
        let x_max = lcd
            .iter()
            .enumerate()
            .filter(|(_, pixel)| **pixel != 0)
            .map(|(index, _)| index % LCD_WIDTH)
            .max()
            .unwrap();
        let y_min = first / LCD_WIDTH;
        let y_max = last / LCD_WIDTH;
        for y in y_min..=y_max {
            let row = &lcd[y * LCD_WIDTH..(y + 1) * LCD_WIDTH];
            println!(
                "{:02}: {}",
                y,
                row[x_min..=x_max]
                    .iter()
                    .map(|pixel| if *pixel == 0 { ' ' } else { '#' })
                    .collect::<String>()
            );
        }
    }

    #[test]
    fn indicators_follow_the_model_and_both_lcd_planes() {
        let mut ex = Machine::initialize(&vec![0; ROM_SIZE]);
        ex.screen[2] = 1;
        assert_eq!(ex.indicators().collect::<Vec<_>>(), [(2, "M")]);
        let mut cw = Machine::initialize(&vec![0; CW_SIZE]);
        cw.screen[1] = 1;
        cw.ram[0x89004] = 1;
        assert_eq!(cw.indicators().collect::<Vec<_>>(), [(1, "S"), (4, "DEG")]);
    }

    #[test]
    fn rejects_unknown_images() {
        assert!(Machine::from_image(&[]).is_err());
        assert!(Machine::from_image(&[0; ROM_SIZE]).is_err());
    }

    #[test]
    fn validates_image_and_maps_reset_state() {
        if !PathBuf::from("../../roms/fx-991ex/guest.bin").exists() {
            return;
        }
        let rom = fixture();
        let machine = Machine::new(&rom).unwrap();
        assert_eq!(machine.pc(), 0x9980);
        assert_eq!(machine.cpu.sp, 0xf000);
        assert_eq!(machine.lcd().len(), LCD_WIDTH * LCD_HEIGHT);
        let mut wrong = rom;
        wrong[0] ^= 1;
        assert!(Machine::new(&wrong).is_err());
    }

    #[test]
    fn mailbox_wake_sets_pending_irq_and_guest_can_clear_it() {
        let mut machine = Machine::initialize(&[0; ROM_SIZE]);
        machine.cpu.psw |= 0x08;
        machine.cpu.pc = 0x100;
        machine.interrupt_enable = MAILBOX_WAKE_IRQ_BIT;
        machine.run_mode = RunMode::Stop;
        machine.dispatch_mailbox();
        machine.accept_interrupt();
        assert_eq!(
            machine.interrupt_pending & MAILBOX_WAKE_IRQ_BIT,
            MAILBOX_WAKE_IRQ_BIT
        );
        assert_eq!(machine.cpu.elevel(), 1);
        assert_eq!(
            machine.cpu.pc(),
            machine.rom[0x12] as u32 | ((machine.rom[0x13] as u32) << 8)
        );

        let mut bus = MachineBus::new(
            machine.ti,
            machine.physical,
            &machine.rom,
            &mut machine.flash,
            &mut machine.ram,
            &mut machine.screen,
            &mut machine.interrupt_enable,
            &mut machine.interrupt_pending,
            &mut machine.timer,
            &mut machine.run_mode,
            &mut machine.stpacp,
            &mut machine.stpacp_last,
            &mut machine.stop_acceptor_enabled,
            &mut machine.screen_mode,
            &mut machine.screen_range,
            &mut machine.screen_contrast,
        );
        bus.write_data(0xf014, 0);
        assert_eq!(bus.read_data(0xf014) & 0x20, 0);
    }

    #[test]
    fn mailbox_commands_queue_keys_and_copy_lcd_frames() {
        let mut machine = Machine::initialize(&[0; ROM_SIZE]);
        machine.screen[32] = 0x81;
        machine.copy_screen_to_lcd();
        assert_eq!(machine.lcd[0], 255);
        assert_eq!(machine.lcd[7], 255);
        assert_eq!(machine.lcd[8], 0);

        machine.key(0x0108, false);
        machine.key(0x0108, true);
        assert_eq!(machine.key_queue, [(1, 8)]);
        assert_eq!(&machine.ram[MAILBOX_KEY_A..=MAILBOX_KEY_B], &[0, 0]);

        machine.ram[MAILBOX_COMMAND] = 1;
        machine.dispatch_mailbox();
        assert!(machine.key_queue.is_empty());
        assert_eq!(&machine.ram[MAILBOX_KEY_A..=MAILBOX_KEY_B], &[1, 8]);
        assert_eq!(
            machine.interrupt_pending & MAILBOX_WAKE_IRQ_BIT,
            MAILBOX_WAKE_IRQ_BIT
        );

        machine.screen[32] = 0;
        machine.ram[MAILBOX_COMMAND] = 4;
        machine.dispatch_mailbox();
        assert!(machine.lcd.iter().all(|pixel| *pixel == 0));

        machine.key(0x0410, true);
        machine.ram[MAILBOX_COMMAND] = 2;
        machine.dispatch_mailbox();
        assert_eq!(machine.ram[MAILBOX_COMMAND], 1);
        assert!(machine.key_queue.is_empty());

        machine.key(0x0102, true);
        let frame = machine.lcd.clone();
        machine.ram[MAILBOX_COMMAND] = 8;
        machine.dispatch_mailbox();
        assert_eq!(machine.ram[MAILBOX_COMMAND], 0);
        assert_eq!(machine.key_queue, [(1, 2)]);
        assert_eq!(machine.lcd, frame);

        machine.ram[MAILBOX_COMMAND] = 1;
        machine.dispatch_mailbox();
        assert!(machine.key_queue.is_empty());
        assert_eq!(&machine.ram[MAILBOX_KEY_A..=MAILBOX_KEY_B], &[1, 2]);
        machine.ram[MAILBOX_COMMAND] = 1;
        machine.dispatch_mailbox();
        assert_eq!(&machine.ram[MAILBOX_KEY_A..=MAILBOX_KEY_B], &[0, 0]);
    }

    #[test]
    fn timer_divider_advances_at_ten_kilohertz() {
        let mut timer = Timer {
            interval: 1,
            control: 1,
            ..Timer::default()
        };
        for _ in 0..104 {
            assert!(!timer.tick(true, false));
        }
        assert_eq!(timer.counter, 0);
        assert!(!timer.tick(true, false));
        assert_eq!(timer.counter, 1);
        for _ in 0..104 {
            assert!(!timer.tick(true, false));
        }
        assert!(timer.tick(true, false));
        assert_eq!(timer.counter, 1);
    }

    #[test]
    fn timer_generates_enabled_maskable_interrupts_until_pending_is_cleared() {
        let mut machine = Machine::initialize(&[0; ROM_SIZE]);
        machine.timer.interval = 1;
        machine.timer.counter = 1;
        machine.timer.control = 1;
        machine.timer.divider_phase = TIMER_BASE_CLOCK_HZ - TIMER_TICK_HZ;
        machine.interrupt_enable = TIMER_IRQ_BIT;
        machine.cpu.psw = 0x08;

        let raised = machine.tick_timer();
        assert!(raised);
        assert!(machine.active_interrupts[TIMER_IRQ_INDEX]);
        machine.accept_interrupt();
        assert_eq!(machine.interrupt_pending & TIMER_IRQ_BIT, TIMER_IRQ_BIT);
        assert_eq!(machine.cpu.elevel(), 1);
        assert_eq!(machine.cpu.epsw[1], 0x08);
        if raised && machine.interrupt_pending & TIMER_IRQ_BIT != 0 {
            machine.timer.raise_required = false;
        }

        machine.interrupt_pending &= !TIMER_IRQ_BIT;
        machine.timer.divider_phase = TIMER_BASE_CLOCK_HZ - TIMER_TICK_HZ;
        assert!(machine.tick_timer());
        assert!(machine.active_interrupts[TIMER_IRQ_INDEX]);
    }

    #[test]
    fn headless_boot_and_key_entry() {
        // Right-aligned result glyphs, one bit per pixel from row 32 onwards.
        let mut three = [0u32; 32];
        three[17..29]
            .copy_from_slice(&[0xfc, 0x1c6, 0x183, 3, 6, 0x7c, 6, 3, 3, 0x183, 0x1c6, 0xfc]);
        let mut fifty_six = [0; 32];
        fifty_six[17..29].copy_from_slice(&[
            0x7f87e, 0x7f0c7, 0x40183, 0x40180, 0x7e1bc, 0xc31c6, 0x81983, 0x1983, 0x1983, 0xc1983,
            0xe30c6, 0x7e07c,
        ]);
        let mut third = three.map(|row| row << 2);
        third[..12].copy_from_slice(&[
            0xc0, 0x3c0, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0, 0xc0, 0x3f0,
        ]);
        third[14] = 0x3fff;
        for (keys, expected) in [
            ([0x0101, 0x0108, 0x0102], three),
            ([0x0401, 0x0208, 0x0402], fifty_six),
            ([0x0101, 0x0210, 0x0104], third),
        ] {
            check_calculation(keys, expected);
        }
    }

    fn check_calculation(keys: [u16; 3], expected: [u32; 32]) {
        let mut machine = Machine::new(&fixture()).unwrap();
        let mut pc_counts = HashMap::new();
        let mut halted = false;
        let mut idle_pc = None;
        for _ in 0..20_000_000 {
            machine.run(1).expect("boot guest");
            let pc = machine.pc();
            *pc_counts.entry(pc).or_insert(0usize) += 1;
            if machine.run_mode != RunMode::Run {
                halted = true;
                break;
            }
            if pc_counts[&pc] >= 100_000 {
                idle_pc = Some(pc);
                break;
            }
        }
        println!(
            "boot pc=0x{:06x}, unique PCs={}, halted={}, idle loop={:?}, screen_mode={}, screen_bytes={}",
            machine.pc(),
            pc_counts.len(),
            halted,
            idle_pc,
            machine.screen_mode,
            machine.screen.iter().filter(|byte| **byte != 0).count()
        );
        dump_lcd(machine.lcd(), "before keys");

        machine.run(1_048_576).expect("idle for one second");
        dump_lcd(machine.lcd(), "after one second idle");

        for code in keys {
            machine.key(code, true);
            run_until_key_consumed(&mut machine);
            machine.key(code, false);
            machine.run(SETTLE_TICKS).expect("settle after key");
            println!(
                "after key {code:04X}: pc=0x{:06x}, pending={:04X}, screen bytes={}",
                machine.pc(),
                machine.interrupt_pending,
                machine.screen.iter().filter(|byte| **byte != 0).count()
            );
        }
        dump_lcd(machine.lcd(), "after 1 + 2");
        let expression_frame = machine.lcd.clone();
        assert!(expression_frame.iter().any(|pixel| *pixel != 0));

        machine.key(0x0140, true);
        run_until_key_consumed(&mut machine);
        machine.key(0x0140, false);
        machine.run(SETTLE_TICKS).expect("settle after equals");
        println!(
            "after keys: pc=0x{:06x}, screen_mode={}, screen_bytes={}, run_mode={}, key={:02X}:{:02X}, pending={:04X}, enabled={:04X}",
            machine.pc(),
            machine.screen_mode,
            machine.screen.iter().filter(|byte| **byte != 0).count(),
            match machine.run_mode {
                RunMode::Run => "run",
                RunMode::Halt => "halt",
                RunMode::Stop => "stop",
            },
            machine.ram[0x48e01],
            machine.ram[0x48e02],
            machine.interrupt_pending,
            machine.interrupt_enable,
        );
        dump_lcd(machine.lcd(), "after =");
        assert_ne!(machine.lcd, expression_frame);
        assert_eq!(machine.lcd().len(), LCD_WIDTH * LCD_HEIGHT);
        for (row, mask) in machine
            .lcd()
            .as_chunks::<LCD_WIDTH>()
            .0
            .iter()
            .skip(32)
            .zip(expected)
        {
            assert!(row[..LCD_WIDTH - 32].iter().all(|&pixel| pixel == 0));
            let actual = row[LCD_WIDTH - 32..]
                .iter()
                .fold(0u32, |acc, &v| acc * 2 + u32::from(v != 0));
            assert_eq!(actual, mask, "keys {keys:x?}");
        }
    }

    #[test]
    fn headless_cursor() {
        for period in [1, 16, 33] {
            let mut m = Machine::new(&fixture()).unwrap();
            let start = Instant::now();
            let mut prev = m.lcd.clone();
            let mut changes = Vec::new();
            for ms in (0..4000).step_by(period) {
                m.run_at(20_000, start + Duration::from_millis(ms)).unwrap();
                if m.lcd != prev {
                    assert_eq!(m.lcd.iter().zip(&prev).filter(|(a, b)| a != b).count(), 39);
                    changes.push(ms);
                    prev.clone_from(&m.lcd);
                }
            }
            eprintln!("{period} ms frames, cursor transitions at {changes:?} ms");
            assert!(changes.len() >= 7);
            assert!(changes
                .windows(2)
                .all(|pair| (540..540 + period as u64).contains(&(pair[1] - pair[0]))));
            m.key(0x0101, true);
            m.run_at(20_000, start + Duration::from_millis(4000))
                .unwrap();
            assert!(m.key_queue.is_empty());
            assert_ne!(m.lcd, prev);
        }
    }

    #[test]
    fn headless_delay_and_reset() {
        let mut m = Machine::new(&fixture()).unwrap();
        m.run_mode = RunMode::Stop;
        m.timer.interval = 807;
        let now = Instant::now();
        m.run_at(1, now).unwrap();
        m.key(0x0101, true);
        m.run_at(1, now + Duration::from_millis(99)).unwrap();
        assert_eq!(m.deadline, Some(now + Duration::from_millis(100)));
        m.run_at(1, now + Duration::from_millis(100)).unwrap();
        assert!(m.deadline.is_none());
        assert_eq!(m.key_queue.len(), 1);
        m.run_mode = RunMode::Stop;
        m.run_at(1, now + Duration::from_millis(101)).unwrap();
        assert!(m.deadline.is_some());
        m.key(0, true);
        assert!(m.deadline.is_none() && m.key_queue.is_empty());
    }
}

#[test]
fn headless_cw_arithmetic() {
    let path = std::path::Path::new("../../roms/fx-991cw/guest.bin");
    if !path.exists() {
        eprintln!("Skipping CW arithmetic without {}", path.display());
        return;
    }
    let rom = std::fs::read(path).unwrap();
    // SHA-256 of inspected 192x64 LCD frames for 6 op 3.
    for (op, expected) in [
        (
            0x0108,
            "f10ac020871c17702dbcc39754608cc7f24d85ec8a762e3d8bb496349e270f62",
        ), // 9
        (
            0x0110,
            "93b196429f9d222804a83053454f29efdebe3c5a74803a578ad2c7aecd3448d2",
        ), // 3
        (
            0x0208,
            "19189720b90db6536ae983bbccdc24f1332bceaec6eb887199c98e43e646f358",
        ), // 18
        (
            0x0210,
            "750383812665c871305eceb5c62825410a22339e885f4529147fb6559771033b",
        ), // 2
    ] {
        let mut m = Machine::for_guest(Guest::Cw991, &rom).unwrap();
        m.run(2_000_000).unwrap();
        assert!(m.lcd().contains(&255));
        for k in [0x4008, 0x0204, op, 0x0104, 0x0140] {
            m.key(k, true);
            m.key(k, false);
            m.run(2_000_000).unwrap();
            assert!(m.key_queue.is_empty());
        }
        let actual: String = sha256(m.lcd()).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(actual, expected);
    }
}

#[test]
fn headless_cw_english_and_indicators() {
    for (model, expected) in [
        (
            "fx-991cw",
            "25b329a89212c9c4008ec34cf08b932b6c41e28089758bb36b60157df4988945",
        ),
        (
            "fx-991cncw",
            "fe7623a0c692a51da46e61d5e6b198113083ce42e89a3b64c27b59dbb9b4c624",
        ),
    ] {
        let path = std::path::Path::new("../../roms")
            .join(model)
            .join("guest.bin");
        if !path.exists() {
            eprintln!("Skipping {model} without {}", path.display());
            continue;
        }
        let (_, mut m) = Machine::from_image(&std::fs::read(path).unwrap()).unwrap();
        let mut now = Instant::now();
        for key in [0, 0x4008, 0x2001] {
            if key != 0 {
                m.key(key, true);
                m.key(key, false);
            }
            for _ in 0..9 {
                now += Duration::from_millis(16);
                m.run_at(20_000, now).unwrap();
            }
            if key == 0 {
                let actual: String = sha256(m.lcd()).iter().map(|b| format!("{b:02x}")).collect();
                assert_eq!(actual, expected, "{model} English Home");
            } else {
                let labels: Vec<_> = m.indicators().map(|(_, label)| label).collect();
                assert!(
                    labels.contains(&"DEG") && labels.contains(&"Math"),
                    "{model} {labels:?}"
                );
                if key == 0x4008 {
                    assert!(!labels.contains(&"S"));
                } else {
                    assert!(labels.contains(&"S"), "{model} {labels:?}");
                }
            }
        }
    }
}

#[test]
fn headless_regional_x_key_timing() {
    for id in [
        "fx-82arx",
        "fx-82cex",
        "fx-85gtx",
        "fx-97sgx",
        "fx-991cex",
        "fx-991dex",
        "fx-991dex-cy251f",
        "fx-82ex-cy230e",
        "fx-991ex-hardware",
        "fx-jp700",
        "fx-jp900",
        "fx-530az",
        "fx-580vnx",
        "fx-991cnx-c",
        "fx-991cnx-f",
    ] {
        let path = std::path::Path::new("../../roms")
            .join(id)
            .join("guest.bin");
        if !path.exists() {
            eprintln!("Skipping {id} without {}", path.display());
            continue;
        }
        let rom = std::fs::read(path).unwrap();
        for delay in [0, 500_000] {
            let (_, mut machine) = Machine::from_image(&rom).unwrap();
            for key in [0x0101, 0x0108, 0x0102, 0x0140] {
                machine.key(key, true);
                machine.key(key, false);
                machine.run(delay).unwrap();
            }
            machine.run(1_000_000).unwrap();
            let frame: String = sha256(machine.lcd())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!(
                frame, "c39bfb143325964fc30ebaaf67e1b26352fa7a07d8585d0fb83205fb9dda1eac",
                "{id} at {delay} steps"
            );
        }
    }
}

#[test]
fn headless_regional_desktop() {
    for id in [
        "fx-82lax",
        "fx-570lax",
        "fx-82dex",
        "fx-87dex",
        "fx-92b-speciale-college",
        "fx-95arx",
        "fx-570arx",
        "fx-85cex",
        "fx-991rsx",
        "fx-82spx",
        "fx-570spx",
        "fx-92-speciale-college",
    ] {
        let path = std::path::Path::new("../../roms")
            .join(id)
            .join("guest.bin");
        if !path.exists() {
            eprintln!("Skipping {id} without {}", path.display());
            continue;
        }
        let rom = std::fs::read(&path).unwrap();
        let (found, mut m) = Machine::from_image(&rom).unwrap();
        for key in [0x0101, 0x0108, 0x0102, 0x0140] {
            m.key(key, true);
            m.key(key, false);
            m.run(200_000).unwrap();
        }
        m.run(1_000_000).unwrap();
        let glyph: Vec<u16> = (0..12)
            .map(|i| {
                m.lcd()[(49 + i) * 192..(50 + i) * 192][183..]
                    .iter()
                    .fold(0u16, |bits, &v| (bits << 1) | u16::from(v != 0))
            })
            .collect();
        assert!(
            glyph == [0xfc, 0x1c6, 0x183, 3, 6, 0x7c, 6, 3, 3, 0x183, 0x1c6, 0xfc]
                || glyph == [252, 510, 390, 6, 6, 124, 126, 6, 6, 390, 510, 252],
            "{id} ({found:?}) did not show 3: {glyph:?}"
        );
        eprintln!("{id}: {found:?} ok");
    }
}

#[test]
fn headless_pack_cw_arithmetic() {
    for (id, guest) in [
        ("fx-82decw", Guest::CnCw991),
        ("fx-8200au", Guest::CnCw991),
        ("fx-9910cw", Guest::CnCw991),
        ("fx-jp700cw", Guest::CnCw991),
        ("fx-880btg", Guest::CnCw991),
        ("fx-991cw-ey005a", Guest::CnCw991),
        ("fx-92b-secondaire", Guest::CnCw991),
        ("fx-999cncw", Guest::CnCw991),
        ("fx-810de-cw", Guest::Cw991),
        ("graph-light", Guest::Cw991),
    ] {
        let path = std::path::Path::new("../../roms")
            .join(id)
            .join("guest.bin");
        if !path.exists() {
            eprintln!("Skipping {id} without {}", path.display());
            continue;
        }
        let rom = std::fs::read(&path).unwrap();
        let (found, mut m) = Machine::from_image(&rom).unwrap();
        assert_eq!(found, guest, "{id}");
        for key in [0x4008, 0x0101, 0x0108, 0x0102, 0x0140] {
            m.run(2_000_000).unwrap();
            m.key(key, true);
            m.run(2_000_000).unwrap();
            m.key(key, false);
        }
        m.run(2_000_000).unwrap();
        let glyph: Vec<u16> = (0..12)
            .map(|i| {
                m.lcd()[(49 + i) * 192..(50 + i) * 192][183..]
                    .iter()
                    .fold(0u16, |bits, &v| (bits << 1) | u16::from(v != 0))
            })
            .collect();
        assert!(
            glyph == [0xfc, 0x1c6, 0x183, 3, 6, 0x7c, 6, 3, 3, 0x183, 0x1c6, 0xfc]
                || glyph == [252, 510, 390, 6, 6, 124, 126, 6, 6, 390, 510, 252],
            "{id} did not show 3"
        );
        eprintln!("{id}: {found:?} ok");
    }
}

#[test]
fn headless_ti30x_arithmetic() {
    for (id, guest) in [
        ("ti-30x-plus-mathprint", Guest::Ti30xPlus),
        ("ti-30x-prio-mathprint", Guest::Ti30xPrio),
        ("ti-30x-pro-mathprint", Guest::Ti30xPro),
    ] {
        let path = std::path::Path::new("../../roms")
            .join(id)
            .join("guest.bin");
        if !path.exists() {
            eprintln!("Skipping {id} without {}", path.display());
            continue;
        }
        let rom = std::fs::read(&path).unwrap();
        let (found, mut m) = Machine::from_image(&rom).unwrap();
        assert_eq!(found, guest, "{id}");
        // Wait for the boot screen to finish and the guest to request a key.
        m.run(2_000_000).unwrap();
        assert!(m.lcd().iter().any(|&p| p != 0), "{id} blank boot screen");
        // Kiko codes from the emulator package: 1, +, 2, enter.
        for key in [10u16, 35, 18, 33] {
            m.key(key, true);
            m.run(2_000_000).unwrap();
            m.key(key, false);
            m.run(100_000).unwrap();
        }
        let rows: Vec<u16> = (1..15)
            .map(|y| {
                m.lcd()[y * 192 + 181..y * 192 + 191]
                    .iter()
                    .fold(0u16, |bits, &v| (bits << 1) | u16::from(v != 0))
            })
            .collect();
        assert_eq!(
            rows,
            [
                0x0fc, 0x1fe, 0x386, 0x303, 0x003, 0x007, 0x07e, 0x07c, 0x006, 0x003, 0x303, 0x387,
                0x1fe, 0x0fc
            ],
            "{id} did not show 3"
        );
        eprintln!("{id}: {found:?} ok");
    }
}

#[test]
fn headless_fx5800p_arithmetic() {
    let path = std::path::Path::new("../../roms/fx-5800p/guest.bin");
    if !path.exists() {
        eprintln!("Skipping fx-5800P without {}", path.display());
        return;
    }
    let rom = std::fs::read(path).unwrap();
    // The last cell of the bottom LCD line, as five-bit rows.
    let cell = |m: &Machine| -> Vec<u8> {
        m.lcd()[96..]
            .chunks_exact(96)
            .map(|row| {
                row[91..]
                    .iter()
                    .fold(0, |bits, &v| (bits << 1) | u8::from(v != 0))
            })
            .skip_while(|&bits| bits == 0)
            .collect()
    };
    for delay in [0, 1_500_000] {
        for (op, second, expected) in [
            (0x4040, 0x0420, [14, 17, 1, 6, 1, 17, 14]), // 1 + 2 = 3
            (0x0208, 0x0201, [2, 6, 10, 10, 18, 31, 2]), // 1 x 4 = 4
            (0x8040, 0x0410, [4, 12, 4, 4, 4, 4, 14]),   // 1 / 1 = 1
        ] {
            let (guest, mut m) = Machine::from_image(&rom).unwrap();
            assert_eq!(guest, Guest::Fx5800);
            // The first 1 picks COMP from the start-up MODE menu.
            for key in [0x0410, 0x0410, op, second, 0x0840] {
                m.key(key, true);
                m.key(key, false);
                m.run(delay).unwrap();
            }
            m.run(3_000_000).unwrap();
            assert!(m.key_queue.is_empty());
            let shown = cell(&m);
            assert_eq!(
                shown.get(..7),
                Some(&expected[..]),
                "{op:04x} at {delay} steps: {shown:?}"
            );
        }
    }
}
