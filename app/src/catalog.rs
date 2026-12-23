use ex_machine::Guest;
use std::sync::LazyLock;

#[path = "panels/classwiz.rs"]
pub mod classwiz;
#[path = "panels/regional.rs"]
mod regional;
#[path = "panels/ti.rs"]
pub mod ti;
use color_machine::panel as color;
#[cfg(feature = "mono")]
use mono_panel as mono;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Profile {
    ClassPad(&'static str),
    ClassWiz(Guest),
    Vintage(&'static str),
    Graph(&'static str),
    Plus(&'static str),
    #[cfg(feature = "mono")]
    Mono(&'static str),
    Color {
        id: &'static str,
        board: &'static str,
        version: &'static str,
        edition: &'static str,
    },
}

pub struct Model {
    pub name: &'static str,
    pub guest: Profile,
    pub id: &'static str,
    #[cfg(feature = "bundled")]
    pub image: &'static [u8],
    #[cfg(feature = "bundled")]
    pub face: &'static [u8],
    #[cfg(any(web, test))]
    face_name: &'static str,
}

#[cfg(any(web, test))]
impl Model {
    /// The folder of its face picture, which models can share.
    pub fn face_id(&self) -> &'static str {
        match self.face_name.split_once("roms/") {
            Some((_, path)) => path.split('/').next().unwrap_or(path),
            None => self.face_name.trim_matches('"'),
        }
    }
}

macro_rules! model {
    ($id:literal, $name:literal, $guest:ident) => {
        model!($id, $name, Profile::ClassWiz(Guest::$guest))
    };
    ($id:literal, $name:literal, $guest:expr) => {
        model!($id, $name, $guest, $id)
    };
    ($id:literal, $name:literal, $guest:expr, $face:literal) => {
        Model {
            name: $name,
            guest: $guest,
            id: $id,
            #[cfg(feature = "bundled")]
            image: include_bytes!(concat!("../../roms/", $id, "/guest.bin")),
            #[cfg(feature = "bundled")]
            face: include_bytes!(concat!("../../roms/", $face, "/face.png")),
            #[cfg(any(web, test))]
            face_name: stringify!($face),
        }
    };
}

macro_rules! graph {
    ($id:literal, $name:literal) => {
        graph!($id, $name, $id)
    };
    // Another version of the model named last, whose face it shares.
    ($id:literal, $name:literal, $panel:literal) => {
        model!($id, $name, Profile::Graph($id), $panel)
    };
}
macro_rules! vintage {
    ($id:literal, $name:literal) => {
        model!($id, $name, Profile::Vintage($id))
    };
}

macro_rules! plus {
    ($id:literal, $name:literal) => {
        model!($id, $name, Profile::Plus($id))
    };
}

#[cfg(feature = "mono")]
macro_rules! mono_model {
    ($id:literal, $name:literal, $face:literal) => {
        Model {
            name: $name,
            guest: Profile::Mono($id),
            id: $id,
            #[cfg(feature = "bundled")]
            image: include_bytes!(concat!("../../roms/mono/", $id, ".guest")),
            #[cfg(feature = "bundled")]
            face: include_bytes!(concat!("../../roms/mono-panel/", $face, "/face.png")),
            #[cfg(any(web, test))]
            face_name: stringify!($face),
        }
    };
}

macro_rules! color {
    ($id:literal, $name:literal, $board:literal, $version:literal, $face:expr) => {
        Model {
            name: $name,
            guest: Profile::Color {
                id: $id,
                board: $board,
                version: $version,
                edition: concat!("OS ", $version, " · ", $board),
            },
            id: $id,
            #[cfg(feature = "bundled")]
            image: include_bytes!(concat!("../../roms/", $id, "/guest.bin")),
            #[cfg(feature = "bundled")]
            face: $face,
            #[cfg(any(web, test))]
            face_name: stringify!($face),
        }
    };
}

macro_rules! classpad {
    ($id:literal, $name:literal, $version:literal, $face:expr) => {
        Model {
            name: $name,
            guest: Profile::ClassPad($version),
            id: $id,
            #[cfg(feature = "bundled")]
            image: include_bytes!(concat!("../../roms/", $id, "/guest.bin")),
            #[cfg(feature = "bundled")]
            face: $face,
            #[cfg(any(web, test))]
            face_name: stringify!($face),
        }
    };
}

pub static MODELS: &[Model] = &[
    model!("fx-991ex", "fx-991EX", Ex991),
    model!("fx-570ex", "fx-570EX", Ex991),
    model!("fx-82ex", "fx-82EX", Ex82),
    model!("fx-85ex", "fx-85EX", Ex82),
    model!("fx-350ex", "fx-350EX", Ex82),
    model!("fx-82cnx", "fx-82CN X", Cn82),
    model!("fx-350cnx", "fx-350CN X", Cn82),
    model!("fx-991cnx", "fx-991CN X", Cn991),
    model!("fx-991cnx-c", "fx-991CN X", Cn991C),
    model!("fx-991cnx-f", "fx-991CN X", Cn991F),
    model!("fx-580vnx", "fx-580VN X", Vn580),
    model!(
        "fx-92-plus-speciale-college",
        "fx-92+ Spéciale Collège",
        College92
    ),
    model!("fx-991lax", "fx-991LA X", La991),
    model!("fx-82lax", "fx-82LA X", La991),
    model!("fx-350lax", "fx-350LA X", La991),
    model!("fx-570lax", "fx-570LA X", La991),
    model!("fx-82dex", "fx-82DE X", XDeDesktop),
    model!("fx-85dex", "fx-85DE X", XDeDesktop),
    model!("fx-87dex", "fx-87DE X", XDeDesktop),
    model!(
        "fx-92-speciale-college",
        "fx-92 Spéciale Collège",
        XCollegeOld
    ),
    model!(
        "fx-92b-speciale-college",
        "fx-92B Spéciale Collège",
        XCollegeB
    ),
    model!("fx-95arx", "fx-95AR X", XArDesktop),
    model!("fx-570arx", "fx-570AR X", XArDesktop),
    model!("fx-991arx", "fx-991AR X", XArDesktop),
    model!("fx-85cex", "fx-85CE X", XCeDesktop),
    model!("fx-350cex", "fx-350CE X", XCeDesktop),
    model!("fx-991rsx", "fx-991RS X", XRsDesktop),
    model!("fx-82spx", "fx-82SP X", XSpDesktop),
    model!("fx-82spx-2", "fx-82SP X II", XSpDesktop),
    model!("fx-85spx-2", "fx-85SP X II", XSpDesktop),
    model!("fx-350spx", "fx-350SP X", XSpDesktop),
    model!("fx-350spx-2", "fx-350SP X II", XSpDesktop),
    model!("fx-570spx", "fx-570SP X", XSpDesktop),
    model!("fx-570spx-2", "fx-570SP X II", XSpDesktop),
    model!("fx-991spx", "fx-991SP X", XSpDesktop),
    model!("fx-991spx-2", "fx-991SP X II", XSpDesktop),
    model!("fx-991cw", "fx-991CW", Cw991),
    model!("fx-991cw-ey005a", "fx-991CW", CnCw991),
    model!("fx-991cncw", "fx-991CN CW", CnCw991),
    model!("fx-82decw", "fx-82DE CW", CnCw991),
    model!("fx-8200au", "fx-8200 AU", CnCw991),
    model!("fx-9910cw", "fx-9910CW", CnCw991),
    model!("fx-jp700cw", "fx-JP700CW", CnCw991),
    model!("fx-880btg", "fx-880BTG", CnCw991),
    model!("fx-92b-secondaire", "fx-92B Secondaire", CnCw991),
    model!("fx-999cncw", "fx-999CN CW", CnCw991),
    model!("fx-810de-cw", "fx-810DE CW", Cw991),
    model!("graph-light", "Graph Light", Cw991),
    plus!("fx-570vnplus", "fx-570VN PLUS"),
    plus!("fx-82la-350la-plus-2", "fx-82LA PLUS"),
    plus!("fx-82la-350la-plus-2", "fx-350LA PLUS"),
    plus!("fx-570la-991la-plus-2", "fx-570LA PLUS"),
    plus!("fx-570la-991la-plus-2", "fx-991LA PLUS"),
    plus!("fx-87deplus-2", "fx-87DE PLUS"),
    plus!("fx-991idplus-2", "fx-991ID PLUS"),
    plus!("fx-82zaplus-2", "fx-82ZA PLUS II"),
    plus!("fx-991zaplus-2", "fx-991ZA PLUS II"),
    model!("fx-82arx", "fx-82AR X", X82ARX),
    model!("fx-82cex", "fx-82CE X", X82CEX),
    model!("fx-83gtx", "fx-83GT X", X83GTX),
    model!("fx-85gtx", "fx-85GT X", X85GTX),
    model!("fx-97sgx", "fx-97SG X", X97SGX),
    model!("fx-991cex", "fx-991CE X", X991CEX),
    model!("fx-991dex", "fx-991DE X", X991DEX),
    model!("fx-82ex-cy230e", "fx-82EX", X82EX),
    model!("fx-991dex-cy251f", "fx-991DE X", X991DEX),
    model!("fx-991ex-hardware", "fx-991EX", X991EX),
    model!("fx-jp700", "fx-JP700", XJP700),
    model!("fx-jp900", "fx-JP900", XJP900),
    model!("fx-530az", "fx-530AZ", X530AZ),
    model!("fx-5800p", "fx-5800P", Fx5800),
    model!("fx-570esplus", "fx-570ES PLUS", Es570),
    model!("fx-82esplusa", "fx-82ES PLUS A", Es82A),
    model!("fx-580vnx-desktop", "fx-580VN X", VnDesktop),
    plus!("fx-991esplusc", "fx-991ES PLUS C"),
    plus!("fx-55plus", "fx-55 PLUS"),
    plus!("fx-82esplus", "fx-82ES PLUS"),
    plus!("fx-82es-85es-350esplus-2", "fx-82ES PLUS"),
    plus!("fx-82es-85es-350esplus-2", "fx-85ES PLUS"),
    plus!("fx-82es-85es-350esplus-2", "fx-350ES PLUS"),
    plus!("fx-570es-991esplus-2", "fx-570ES PLUS"),
    plus!("fx-570es-991esplus-2", "fx-991ES PLUS"),
    plus!("fx-300esplus-2", "fx-300ES PLUS"),
    plus!("fx-115esplus-2", "fx-115ES PLUS"),
    plus!("fx-991esplusc-2", "fx-991ES PLUS C"),
    plus!("fx-82auplusii", "fx-82AU PLUS II"),
    plus!("fx-100auplus", "fx-100AU PLUS"),
    plus!("fx-82auplusii-2", "fx-82AU PLUS II"),
    plus!("fx-100auplus-2", "fx-100AU PLUS"),
    plus!("fx-82esplus-black-330", "fx-82/85/350ES PLUS"),
    plus!("fx-82esplus-white-330", "fx-82/85/350ES PLUS"),
    plus!("fx-95sgplus-330", "fx-95SG PLUS"),
    plus!("fx-82auplus-330", "fx-82AU PLUS"),
    plus!("fx-500vnplus-330", "fx-500VN PLUS"),
    plus!("fx-86deplus-330", "fx-86DE PLUS"),
    plus!("fx-92-2dplus-330", "fx-92 Collège 2D+"),
    plus!("fx-570es", "fx-570ES"),
    plus!("fx-82es", "fx-82ES"),
    plus!("fx-570vnplus-2", "fx-570VN PLUS"),
    plus!("fx-82deplus", "fx-82DE PLUS"),
    plus!("fx-82zaplus", "fx-82ZA PLUS"),
    plus!("fx-83gtplus", "fx-83GT PLUS"),
    plus!("fx-86deplus", "fx-86DE PLUS"),
    plus!("fx-92-2dplus", "fx-92 Collège 2D+"),
    plus!("fx-991esplus", "fx-991ES PLUS"),
    #[cfg(feature = "mono")]
    mono_model!("graph85", "GRAPH85", "graph85"),
    #[cfg(feature = "mono")]
    mono_model!("9860", "fx-9860G SD", "9860"),
    color!(
        "fx-cg100-220",
        "fx-CG100",
        "875",
        "02.20.0000",
        include_bytes!("../../roms/fx-cg100/face.png")
    ),
    color!(
        "fx-cg100-210",
        "fx-CG100",
        "875",
        "02.10.0000",
        include_bytes!("../../roms/fx-cg100/face.png")
    ),
    color!(
        "fx-cg100-200",
        "fx-CG100",
        "875",
        "02.00.0000",
        include_bytes!("../../roms/fx-cg100/face.png")
    ),
    color!(
        "graph-math-plus-220",
        "GRAPH MATH+",
        "875",
        "02.20.0000",
        include_bytes!("../../roms/graph-math-plus/face.png")
    ),
    color!(
        "graph-math-plus-210",
        "GRAPH MATH+",
        "875",
        "02.10.0000",
        include_bytes!("../../roms/graph-math-plus/face.png")
    ),
    color!(
        "graph-math-plus-200",
        "GRAPH MATH+",
        "875",
        "02.00.0000",
        include_bytes!("../../roms/graph-math-plus/face.png")
    ),
    color!(
        "fx-1au-graph-220",
        "fx-1AU GRAPH",
        "875",
        "02.20.0000",
        include_bytes!("../../roms/fx-1au-graph/face.png")
    ),
    color!(
        "fx-1au-graph-210",
        "fx-1AU GRAPH",
        "875",
        "02.10.0000",
        include_bytes!("../../roms/fx-1au-graph/face.png")
    ),
    color!(
        "fx-1au-graph-200",
        "fx-1AU GRAPH",
        "875",
        "02.00.0000",
        include_bytes!("../../roms/fx-1au-graph/face.png")
    ),
    color!(
        "fx-cg50",
        "fx-CG50",
        "810A",
        "03.80.0010",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "graph90e",
        "GRAPH 90+E",
        "810A",
        "03.80.0010",
        include_bytes!("../../roms/graph90e/face.png")
    ),
    color!(
        "cg-810f-380",
        "fx-CG50 series",
        "810F",
        "03.80.0010",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "fx-cg50-370",
        "fx-CG50",
        "810A",
        "03.70.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "graph90e-370",
        "GRAPH 90+E",
        "810A",
        "03.70.0000",
        include_bytes!("../../roms/graph90e/face.png")
    ),
    color!(
        "cg-810f-370",
        "fx-CG50 series",
        "810F",
        "03.70.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "fx-cg50-360",
        "fx-CG50",
        "810A",
        "03.60.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "graph90e-360",
        "GRAPH 90+E",
        "810A",
        "03.60.0000",
        include_bytes!("../../roms/graph90e/face.png")
    ),
    color!(
        "cg-810f-360",
        "fx-CG50 series",
        "810F",
        "03.60.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "fx-cg50-350",
        "fx-CG50",
        "810A",
        "03.50.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "graph90e-350",
        "GRAPH 90+E",
        "810A",
        "03.50.0000",
        include_bytes!("../../roms/graph90e/face.png")
    ),
    color!(
        "cg-810f-350",
        "fx-CG50 series",
        "810F",
        "03.50.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "fx-cg50-340",
        "fx-CG50",
        "810A",
        "03.40.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "graph90e-340",
        "GRAPH 90+E",
        "810A",
        "03.40.0000",
        include_bytes!("../../roms/graph90e/face.png")
    ),
    color!(
        "cg-810f-340",
        "fx-CG50 series",
        "810F",
        "03.40.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "fx-cg50-330",
        "fx-CG50",
        "810A",
        "03.30.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "graph90e-330",
        "GRAPH 90+E",
        "810A",
        "03.30.0000",
        include_bytes!("../../roms/graph90e/face.png")
    ),
    color!(
        "cg-810f-330",
        "fx-CG50 series",
        "810F",
        "03.30.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "fx-cg50-320",
        "fx-CG50",
        "810A",
        "03.20.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "graph90e-320",
        "GRAPH 90+E",
        "810A",
        "03.20.0000",
        include_bytes!("../../roms/graph90e/face.png")
    ),
    color!(
        "cg-810f-320",
        "fx-CG50 series",
        "810F",
        "03.20.0000",
        include_bytes!("../../roms/fx-cg50/face.png")
    ),
    color!(
        "cg-755a-312",
        "fx-CG10/20",
        "755A",
        "03.12.0000",
        include_bytes!("../../roms/fx-cg20/face.png")
    ),
    color!(
        "cg-755f-312",
        "fx-CG10/20",
        "755F",
        "03.12.0000",
        include_bytes!("../../roms/fx-cg20/face.png")
    ),
    color!(
        "cg-755a-311",
        "fx-CG10/20",
        "755A",
        "03.11.0000",
        include_bytes!("../../roms/fx-cg20/face.png")
    ),
    color!(
        "cg-755f-311",
        "fx-CG10/20",
        "755F",
        "03.11.0000",
        include_bytes!("../../roms/fx-cg20/face.png")
    ),
    color!(
        "cg-755d-310",
        "fx-CG10/20",
        "755D",
        "03.10.0000",
        include_bytes!("../../roms/fx-cg20/face.png")
    ),
    color!(
        "cg-755f-310",
        "fx-CG10/20",
        "755F",
        "03.10.0000",
        include_bytes!("../../roms/fx-cg20/face.png")
    ),
    color!(
        "cg-755d-200",
        "fx-CG10/20",
        "755D",
        "02.00.0000",
        include_bytes!("../../roms/fx-cg20/face.png")
    ),
    color!(
        "cg-755d-104",
        "fx-CG10/20",
        "755D",
        "01.04.0000",
        include_bytes!("../../roms/fx-cg20/face.png")
    ),
    color!(
        "cg-755d-103",
        "fx-CG10/20",
        "755D",
        "01.03.0000",
        include_bytes!("../../roms/fx-cg20/face.png")
    ),
    color!(
        "cg-755a-102",
        "fx-CG10/20",
        "755A",
        "01.02.0000",
        include_bytes!("../../roms/fx-cg20/face.png")
    ),
    color!(
        "fx-9860gii-sd",
        "fx-9860GII SD",
        "497A",
        "02.11.0000",
        include_bytes!("../../roms/fx-9860gii-sd/face.png")
    ),
    color!(
        "fx-9860gii-sd-204",
        "fx-9860GII SD",
        "497A",
        "02.04.0000",
        include_bytes!("../../roms/fx-9860gii-sd-204/face.png")
    ),
    color!(
        "fx-9860gii-sd-493a",
        "fx-9860GII SD",
        "493A",
        "02.08.0000",
        include_bytes!("../../roms/fx-9860gii-sd-493a/face.png")
    ),
    color!(
        "fx-9860gii-sd-493a-204",
        "fx-9860GII SD",
        "493A",
        "02.04.0000",
        include_bytes!("../../roms/fx-9860gii-sd-493a-204/face.png")
    ),
    color!(
        "fx-9860gii",
        "fx-9860GII",
        "499A",
        "02.11.0000",
        include_bytes!("../../roms/fx-9860gii/face.png")
    ),
    color!(
        "fx-9860gii-204",
        "fx-9860GII",
        "499A",
        "02.04.0000",
        include_bytes!("../../roms/fx-9860gii-204/face.png")
    ),
    color!(
        "fx-9860gii-495a",
        "fx-9860GII",
        "495A",
        "02.08.0000",
        include_bytes!("../../roms/fx-9860gii-495a/face.png")
    ),
    color!(
        "fx-9860gii-495a-204",
        "fx-9860GII",
        "495A",
        "02.04.0000",
        include_bytes!("../../roms/fx-9860gii-495a-204/face.png")
    ),
    color!(
        "fx-9860giis",
        "fx-9860GIIs",
        "498A",
        "02.09.0000",
        include_bytes!("../../roms/fx-9860giis/face.png")
    ),
    color!(
        "fx-9860giis-204",
        "fx-9860GIIs",
        "498A",
        "02.04.0000",
        include_bytes!("../../roms/fx-9860giis-204/face.png")
    ),
    color!(
        "fx-9860gau-plus",
        "fx-9860G AU+",
        "499E",
        "02.09.0000",
        include_bytes!("../../roms/fx-9860gau-plus/face.png")
    ),
    color!(
        "fx-9860gau-plus-204",
        "fx-9860G AU+",
        "499E",
        "02.04.0000",
        include_bytes!("../../roms/fx-9860gau-plus-204/face.png")
    ),
    color!(
        "fx-9860gau",
        "fx-9860G AU",
        "495E",
        "02.08.0000",
        include_bytes!("../../roms/fx-9860gau/face.png")
    ),
    color!(
        "fx-9860gau-204",
        "fx-9860G AU",
        "495E",
        "02.04.0000",
        include_bytes!("../../roms/fx-9860gau-204/face.png")
    ),
    color!(
        "fx-9860g",
        "fx-9860G",
        "80005D7C",
        "02.01.0000",
        include_bytes!("../../roms/fx-9860g/face.png")
    ),
    color!(
        "graph85-sd",
        "GRAPH 85 SD",
        "365E",
        "02.01.0000",
        include_bytes!("../../roms/graph85-sd/face.png")
    ),
    color!(
        "graph75-plus-e",
        "GRAPH 75+E",
        "802A",
        "02.09.0000",
        include_bytes!("../../roms/graph75-plus-e/face.png")
    ),
    color!(
        "graph75-plus",
        "GRAPH 75+",
        "499B",
        "02.09.0000",
        include_bytes!("../../roms/graph75-plus/face.png")
    ),
    color!(
        "graph75-plus-204",
        "GRAPH 75+",
        "499B",
        "02.04.0000",
        include_bytes!("../../roms/graph75-plus-204/face.png")
    ),
    color!(
        "graph75",
        "GRAPH 75",
        "495B",
        "02.08.0000",
        include_bytes!("../../roms/graph75/face.png")
    ),
    color!(
        "graph75-204",
        "GRAPH 75",
        "495B",
        "02.04.0000",
        include_bytes!("../../roms/graph75-204/face.png")
    ),
    color!(
        "graph95",
        "GRAPH 95",
        "497B",
        "02.09.0000",
        include_bytes!("../../roms/graph95/face.png")
    ),
    color!(
        "graph95-204",
        "GRAPH 95",
        "497B",
        "02.04.0000",
        include_bytes!("../../roms/graph95-204/face.png")
    ),
    color!(
        "graph95-493b",
        "GRAPH 95",
        "493B",
        "02.08.0000",
        include_bytes!("../../roms/graph95-493b/face.png")
    ),
    color!(
        "graph95-493b-204",
        "GRAPH 95",
        "493B",
        "02.04.0000",
        include_bytes!("../../roms/graph95-493b-204/face.png")
    ),
    color!(
        "fx-9860giii",
        "fx-9860GIII",
        "835A",
        "03.71.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-837a-371",
        "fx-9860GIII",
        "837A",
        "03.71.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-838a-371",
        "fx-9860GIII",
        "838A",
        "03.71.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-835a-370",
        "fx-9860GIII",
        "835A",
        "03.70.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-837a-370",
        "fx-9860GIII",
        "837A",
        "03.70.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-838a-370",
        "fx-9860GIII",
        "838A",
        "03.70.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-835a-360",
        "fx-9860GIII",
        "835A",
        "03.60.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-837a-360",
        "fx-9860GIII",
        "837A",
        "03.60.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-838a-360",
        "fx-9860GIII",
        "838A",
        "03.60.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-835a-350",
        "fx-9860GIII",
        "835A",
        "03.50.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-837a-350",
        "fx-9860GIII",
        "837A",
        "03.50.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-838a-350",
        "fx-9860GIII",
        "838A",
        "03.50.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-835a-340",
        "fx-9860GIII",
        "835A",
        "03.40.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-837a-340",
        "fx-9860GIII",
        "837A",
        "03.40.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9860giii-838a-340",
        "fx-9860GIII",
        "838A",
        "03.40.0000",
        include_bytes!("../../roms/fx-9860giii/face.png")
    ),
    color!(
        "fx-9750giii",
        "fx-9750GIII",
        "835A",
        "03.71.0000",
        include_bytes!("../../roms/fx-9750giii/face.png")
    ),
    color!(
        "graph35e2",
        "GRAPH 35+E II",
        "835A",
        "03.71.0000",
        include_bytes!("../../roms/graph35e2/face.png")
    ),
    color!(
        "graph35e2-310",
        "GRAPH 35+E II",
        "835A",
        "03.10.0000",
        include_bytes!("../../roms/graph35e2/face.png")
    ),
    plus!("fx-82esplus-black-30d", "fx-82/85/350ES PLUS"),
    plus!("fx-82esplus-white-30d", "fx-82/85/350ES PLUS"),
    plus!("fx-95sgplus-30d", "fx-95SG PLUS"),
    plus!("fx-82auplus-30d", "fx-82AU PLUS"),
    plus!("fx-500vnplus-30d", "fx-500VN PLUS"),
    plus!("fx-92b-2dplus-30d", "fx-92B Collège 2D+"),
    plus!("fx-86deplus-30d", "fx-86DE PLUS"),
    plus!("fx-92-2dplus-30d", "fx-92 Collège 2D+"),
    classpad!(
        "classpad-02.01.7003.0000",
        "fx-CP400",
        "02.01.7003.0000",
        include_bytes!("../../roms/classpad-02.01.7003.0000/face.png")
    ),
    classpad!(
        "classpad-02.01.7001.0000",
        "ClassPad II",
        "02.01.7001.0000",
        include_bytes!("../../roms/classpad-02.01.7001.0000/face.png")
    ),
    classpad!(
        "classpad-02.01.7002.0000",
        "ClassPad II",
        "02.01.7002.0000",
        include_bytes!("../../roms/classpad-02.01.7002.0000/face.png")
    ),
    classpad!(
        "classpad-02.01.6000.0000",
        "ClassPad II",
        "02.01.6000.0000",
        include_bytes!("../../roms/classpad-02.01.7002.0000/face.png")
    ),
    classpad!(
        "classpad-02.01.5000.0000",
        "ClassPad II",
        "02.01.5000.0000",
        include_bytes!("../../roms/classpad-02.01.7002.0000/face.png")
    ),
    classpad!(
        "classpad-02.01.2000.0000",
        "ClassPad II",
        "02.01.2000.0000",
        include_bytes!("../../roms/classpad-02.01.7002.0000/face.png")
    ),
    classpad!(
        "classpad-02.01.1000.0000",
        "ClassPad II",
        "02.01.1000.0000",
        include_bytes!("../../roms/classpad-02.01.7002.0000/face.png")
    ),
    classpad!(
        "classpad-3102",
        "ClassPad 330 PLUS",
        "03.10.2000",
        include_bytes!("../../roms/classpad-3102/face.png")
    ),
    classpad!(
        "classpad-3103",
        "ClassPad 330 PLUS",
        "03.10.3000",
        include_bytes!("../../roms/classpad-3103/face.png")
    ),
    model!("ti-30x-plus-mathprint", "TI-30X Plus MathPrint", Ti30xPlus),
    model!("ti-30x-prio-mathprint", "TI-30X Prio MathPrint", Ti30xPrio),
    model!("ti-30x-pro-mathprint", "TI-30X Pro MathPrint", Ti30xPro),
    vintage!("hp-35", "HP-35"),
    vintage!("hp-35-early", "HP-35"),
    vintage!("hp-45", "HP-45"),
    vintage!("hp-45-early", "HP-45"),
    vintage!("hp-55", "HP-55"),
    vintage!("hp-70", "HP-70"),
    vintage!("hp-80", "HP-80"),
    vintage!("hp-21", "HP-21"),
    vintage!("hp-22", "HP-22"),
    vintage!("hp-25", "HP-25"),
    vintage!("hp-27", "HP-27"),
    vintage!("hp-29c", "HP-29C"),
    vintage!("hp-31e", "HP-31E"),
    vintage!("hp-32e", "HP-32E"),
    vintage!("hp-33e", "HP-33E"),
    vintage!("hp-33c", "HP-33C"),
    vintage!("hp-34c", "HP-34C"),
    vintage!("hp-37e", "HP-37E"),
    vintage!("hp-38e", "HP-38E"),
    vintage!("hp-38c", "HP-38C"),
    vintage!("hp-10c", "HP-10C"),
    vintage!("hp-11c", "HP-11C"),
    vintage!("hp-12c", "HP-12C"),
    vintage!("hp-15c", "HP-15C"),
    vintage!("hp-16c", "HP-16C"),
    vintage!("hp-41c", "HP-41C"),
    vintage!("hp-41cv", "HP-41CV"),
    vintage!("hp-41cx", "HP-41CX"),
    vintage!("sr-50", "SR-50"),
    vintage!("sr-50-early", "SR-50"),
    vintage!("sr-50a", "SR-50A"),
    vintage!("sr-51", "SR-51"),
    vintage!("sr-51a", "SR-51A"),
    vintage!("sr-51-ii", "SR-51-II"),
    vintage!("sr-52", "SR-52"),
    vintage!("sr-56", "SR-56"),
    vintage!("ti-42", "TI-42 MBA"),
    vintage!("ti-55", "TI-55"),
    vintage!("ti-57", "TI-57"),
    vintage!("ti-58", "TI-58"),
    vintage!("ti-58c", "TI-58C"),
    vintage!("ti-59", "TI-59"),
    vintage!("ti-datamath", "TI Datamath"),
    vintage!("sinclair-scientific", "Sinclair Scientific"),
    graph!("hp-48s", "HP 48S"),
    graph!("hp-48s-j", "HP 48S", "hp-48s"),
    graph!("hp-48sx", "HP 48SX"),
    graph!("hp-48sx-j", "HP 48SX", "hp-48sx"),
    graph!("hp-48sx-d", "HP 48SX", "hp-48sx"),
    graph!("hp-48sx-c", "HP 48SX", "hp-48sx"),
    graph!("hp-48sx-b", "HP 48SX", "hp-48sx"),
    graph!("hp-48sx-a", "HP 48SX", "hp-48sx"),
    graph!("hp-48g", "HP 48G"),
    graph!("hp-48g-plus", "HP 48G+"),
    graph!("hp-48gx", "HP 48GX"),
    graph!("hp-48gx-p", "HP 48GX", "hp-48gx"),
    graph!("hp-48gx-m", "HP 48GX", "hp-48gx"),
    graph!("hp-48gx-l", "HP 48GX", "hp-48gx"),
    graph!("hp-48gx-k", "HP 48GX", "hp-48gx"),
    graph!("hp-38g", "HP 38G"),
    graph!("hp-39g", "HP 39G"),
    graph!("hp-40g", "HP 40G"),
    graph!("hp-49g", "HP 49G"),
    graph!("ti-73", "TI-73 Explorer"),
    graph!("ti-73-190", "TI-73 Explorer", "ti-73"),
    graph!("ti-73-185", "TI-73 Explorer", "ti-73"),
    graph!("ti-73-180", "TI-73 Explorer", "ti-73"),
    graph!("ti-73-160", "TI-73 Explorer", "ti-73"),
    graph!("ti-73-150", "TI-73 Explorer", "ti-73"),
    graph!("ti-73-140", "TI-73 Explorer", "ti-73"),
    graph!("ti-73-13007", "TI-73 Explorer", "ti-73"),
    graph!("ti-73-13004", "TI-73 Explorer", "ti-73"),
    graph!("ti-73-12017", "TI-73 Explorer", "ti-73"),
    graph!("ti-83-plus", "TI-83 Plus"),
    graph!("ti-83-plus-118", "TI-83 Plus", "ti-83-plus"),
    graph!("ti-83-plus-117", "TI-83 Plus", "ti-83-plus"),
    graph!("ti-83-plus-116", "TI-83 Plus", "ti-83-plus"),
    graph!("ti-83-plus-115", "TI-83 Plus", "ti-83-plus"),
    graph!("ti-83-plus-114", "TI-83 Plus", "ti-83-plus"),
    graph!("ti-83-plus-113", "TI-83 Plus", "ti-83-plus"),
    graph!("ti-83-plus-112", "TI-83 Plus", "ti-83-plus"),
    graph!("ti-83-plus-110", "TI-83 Plus", "ti-83-plus"),
    graph!("ti-83-plus-103", "TI-83 Plus", "ti-83-plus"),
    graph!("ti-83-plus-se", "TI-83 Plus Silver Edition"),
    graph!("ti-84-evo", "TI-84 Evo"),
    graph!("ti-84-plus", "TI-84 Plus"),
    graph!("ti-84-plus-253mp", "TI-84 Plus", "ti-84-plus"),
    graph!("ti-84-plus-243", "TI-84 Plus", "ti-84-plus"),
    graph!("ti-84-plus-241", "TI-84 Plus", "ti-84-plus"),
    graph!("ti-84-plus-240", "TI-84 Plus", "ti-84-plus"),
    graph!("ti-84-plus-230", "TI-84 Plus", "ti-84-plus"),
    graph!("ti-84-plus-222", "TI-84 Plus", "ti-84-plus"),
    graph!("ti-84-plus-221", "TI-84 Plus", "ti-84-plus"),
    graph!("ti-84-plus-046", "TI-84 Plus", "ti-84-plus"),
    graph!("ti-84-plus-001", "TI-84 Plus", "ti-84-plus"),
    graph!("ti-84-plus-se", "TI-84 Plus Silver Edition"),
    graph!("ti-85", "TI-85"),
    graph!("ti-85-90", "TI-85", "ti-85"),
    graph!("ti-85-80", "TI-85", "ti-85"),
    graph!("ti-85-60", "TI-85", "ti-85"),
    graph!("ti-85-50", "TI-85", "ti-85"),
    graph!("ti-85-40", "TI-85", "ti-85"),
    graph!("ti-85-30a", "TI-85", "ti-85"),
    graph!("ti-86", "TI-86"),
    graph!("ti-86-14", "TI-86", "ti-86"),
    graph!("ti-86-13", "TI-86", "ti-86"),
    graph!("ti-86-12", "TI-86", "ti-86"),
    graph!("ti-89", "TI-89"),
    graph!("ti-89-208", "TI-89", "ti-89"),
    graph!("ti-89-205200008", "TI-89", "ti-89"),
    graph!("ti-89-205200007", "TI-89", "ti-89"),
    graph!("ti-89-203", "TI-89", "ti-89"),
    graph!("ti-89-201", "TI-89", "ti-89"),
    graph!("ti-89-105", "TI-89", "ti-89"),
    graph!("ti-89-100", "TI-89", "ti-89"),
    graph!("ti-89-titanium", "TI-89 Titanium"),
    graph!("ti-89-titanium-301", "TI-89 Titanium", "ti-89-titanium"),
    graph!("ti-89-titanium-300", "TI-89 Titanium", "ti-89-titanium"),
    graph!("ti-92-plus", "TI-92 Plus"),
    graph!("ti-92-plus-208", "TI-92 Plus", "ti-92-plus"),
    graph!("ti-92-plus-205200008", "TI-92 Plus", "ti-92-plus"),
    graph!("ti-92-plus-205200007", "TI-92 Plus", "ti-92-plus"),
    graph!("ti-92-plus-203", "TI-92 Plus", "ti-92-plus"),
    graph!("ti-92-plus-105", "TI-92 Plus", "ti-92-plus"),
    graph!("ti-92-plus-100", "TI-92 Plus", "ti-92-plus"),
    graph!("ti-voyage-200", "Voyage 200"),
    graph!("ti-voyage-200-301", "Voyage 200", "ti-voyage-200"),
    graph!("ti-voyage-200-209", "Voyage 200", "ti-voyage-200"),
    graph!("ti-voyage-200-208", "Voyage 200", "ti-voyage-200"),
    graph!("ti-voyage-200-207", "Voyage 200", "ti-voyage-200"),
];

/// Faces staged from the native emulator packs: size and LCD rectangle in face
/// pixels, measured from each face image.
fn pack_face(id: &str) -> Option<([f32; 2], [f32; 4])> {
    const FACES: &[(&str, [f32; 2], [f32; 4])] = &[
        ("fx-570es", [442., 810.], [54., 122., 301., 116.]),
        ("fx-82es", [442., 810.], [54., 126., 303., 118.]),
        ("fx-570vnplus-2", [442., 810.], [54., 121., 306., 117.]),
        ("fx-82deplus", [442., 810.], [56., 121., 301., 116.]),
        ("fx-82zaplus", [442., 810.], [56., 121., 301., 116.]),
        ("fx-83gtplus", [442., 810.], [56., 121., 301., 116.]),
        ("fx-86deplus", [442., 810.], [56., 121., 301., 116.]),
        ("fx-92-2dplus", [442., 810.], [56., 122., 301., 117.]),
        ("fx-991esplus", [442., 810.], [57., 124., 301., 116.]),
        ("fx-5800p", [400., 787.], [55., 85., 288., 139.]),
        ("fx-991cw-ey005a", ex_panel::cw::SIZE, ex_panel::cw::LCD),
        ("fx-82decw", [284., 575.], [46., 101., 194., 62.]),
        ("fx-8200au", [284., 575.], [42., 101., 198., 62.]),
        ("fx-9910cw", [284., 575.], [46., 99., 192., 62.]),
        ("fx-jp700cw", [284., 575.], [43., 101., 196., 62.]),
        ("fx-880btg", [284., 575.], [48., 97., 189., 62.]),
        ("fx-92b-secondaire", [284., 575.], [43., 100., 197., 62.]),
        ("fx-999cncw", [284., 575.], [47., 99., 190., 62.]),
        ("fx-810de-cw", [284., 575.], [47., 98., 191., 62.]),
        ("graph-light", [501., 1062.], [46., 137., 410., 190.]),
    ];
    FACES.iter().find(|f| f.0 == id).map(|f| (f.1, f.2))
}

/// Pack-sourced panels that replace the shared per-guest panel.
fn pack_panel(id: &str) -> Option<&'static [ex_panel::Key]> {
    static PANELS: LazyLock<Vec<(&str, Vec<ex_panel::Key>)>> = LazyLock::new(|| {
        let mut panels: Vec<(&str, Vec<ex_panel::Key>)> = Vec::new();
        for row in classwiz::PACKS.lines().skip(1) {
            let id = row.split_once(',').unwrap().0;
            if !panels.iter().any(|p| p.0 == id) {
                panels.push((id, classwiz::pack_keys(id)));
            }
        }
        panels
    });
    PANELS.iter().find(|p| p.0 == id).map(|p| p.1.as_slice())
}

impl Model {
    fn uses_x_panel(&self) -> bool {
        matches!(
            self.guest,
            Profile::ClassWiz(
                Guest::Vn580
                    | Guest::VnDesktop
                    | Guest::Cn991C
                    | Guest::Cn991F
                    | Guest::X82ARX
                    | Guest::X82CEX
                    | Guest::X83GTX
                    | Guest::X85GTX
                    | Guest::X97SGX
                    | Guest::X991CEX
                    | Guest::X991DEX
                    | Guest::X991EX
                    | Guest::XJP700
                    | Guest::XJP900
                    | Guest::X530AZ
                    | Guest::XCollegeOld
            )
        )
    }

    pub fn series(&self) -> &'static str {
        match self.guest {
            Profile::ClassWiz(Guest::Cn82 | Guest::Cn991 | Guest::Cn991C | Guest::Cn991F) => "CN X",
            Profile::ClassWiz(Guest::Fx5800) => "Programmable",
            Profile::ClassWiz(Guest::Es570 | Guest::Es82A) => "ES PLUS",
            Profile::ClassWiz(Guest::Vn580 | Guest::VnDesktop) => "VN X",
            Profile::ClassWiz(Guest::College92) => "fx-92+",
            Profile::ClassWiz(Guest::La991) => "LA X",
            Profile::ClassWiz(Guest::X82ARX | Guest::XArDesktop) => "AR X",
            Profile::ClassWiz(Guest::XCeDesktop) => "CE X",
            Profile::ClassWiz(Guest::XDeDesktop) => "DE X",
            Profile::ClassWiz(Guest::XSpDesktop) => "SP X",
            Profile::ClassWiz(Guest::XRsDesktop) => "RS X",
            Profile::ClassWiz(Guest::XCollegeB) => "92B",
            Profile::ClassWiz(Guest::XCollegeOld) => "fx-92",
            Profile::ClassWiz(Guest::X82CEX | Guest::X991CEX) => "CE X",
            Profile::ClassWiz(Guest::X83GTX | Guest::X85GTX) => "GT X",
            Profile::ClassWiz(Guest::X97SGX) => "SG X",
            Profile::ClassWiz(Guest::X991DEX) => "DE X",
            Profile::ClassWiz(Guest::XJP700 | Guest::XJP900) => "JP",
            Profile::ClassWiz(Guest::X530AZ) => "AZ",
            Profile::ClassWiz(Guest::Cw991 | Guest::CnCw991) => "CW",
            Profile::ClassWiz(Guest::Ti30xPlus | Guest::Ti30xPrio | Guest::Ti30xPro) => {
                "TI MathPrint"
            }
            Profile::ClassWiz(_) => "EX",
            Profile::Vintage(id) | Profile::Graph(id) if id.starts_with("hp-") => "HP",
            Profile::Graph(_) => "TI graphing",
            Profile::Vintage("sinclair-scientific") => "Sinclair",
            Profile::Vintage(_) => "TI LED",
            Profile::Plus("fx-55plus") => "PLUS",
            Profile::Plus(id) if id.contains("auplus") => "AU PLUS",
            Profile::Plus(id) if id.contains("2dplus") => "Collège 2D+",
            Profile::Plus(id) if !id.contains("esplus") => "PLUS",
            Profile::Plus(_) => "ES PLUS",
            #[cfg(feature = "mono")]
            Profile::Mono(_) => "Graphing",
            Profile::ClassPad(_) | Profile::Color { .. } => "Graphing",
        }
    }

    pub fn edition(&self) -> &'static str {
        match self.guest {
            Profile::Graph(id) => crate::graph::version(id),
            Profile::Vintage(id) if id.ends_with("-early") => "Early ROM",
            Profile::Vintage("hp-35" | "hp-45" | "sr-50") => "Later ROM",
            Profile::Vintage(_) => "",
            Profile::Plus("fx-82esplus-black-330") => "Disc 330 · Black",
            Profile::Plus("fx-82esplus-white-330") => "Disc 330 · White",
            Profile::Plus("fx-82esplus-black-30d") => "Disc 3.0d · Black",
            Profile::Plus("fx-82esplus-white-30d") => "Disc 3.0d · White",
            Profile::Plus(id) if id.ends_with("-330") => "Disc 330",
            Profile::Plus(id) if id.ends_with("-30d") => "Disc 3.0d",
            Profile::Plus(id) if id.ends_with("-2") => "2nd edition",
            Profile::ClassWiz(Guest::Ti30xPlus | Guest::Ti30xPrio | Guest::Ti30xPro) => "SmartView",
            #[cfg(feature = "mono")]
            Profile::Mono(_) => "",
            Profile::ClassPad(version) => version,
            Profile::Color { edition, .. } => edition,
            _ if self.id == "fx-82ex" => "Desktop",
            _ if self.id == "fx-991cw" => "Desktop EY-031A",
            _ if self.id == "fx-991cw-ey005a" => "Hardware EY-005A",
            _ if self.id == "fx-991dex" => "Hardware CY-251A",
            _ if self.id == "fx-991dex-cy251f" => "Hardware CY-251F",
            Profile::ClassWiz(Guest::X82EX) => "Hardware CY-230E",
            Profile::ClassWiz(Guest::Fx5800 | Guest::Es570 | Guest::Es82A | Guest::Vn580) => {
                "Hardware"
            }
            Profile::ClassWiz(
                Guest::VnDesktop
                | Guest::X83GTX
                | Guest::La991
                | Guest::XArDesktop
                | Guest::XCeDesktop
                | Guest::XDeDesktop
                | Guest::XSpDesktop
                | Guest::XRsDesktop
                | Guest::XCollegeB,
            ) => "Desktop",
            Profile::ClassWiz(Guest::Ex991) if self.id == "fx-991ex" => "Desktop",
            Profile::ClassWiz(Guest::Cn991) => "Desktop CY-239C",
            Profile::ClassWiz(Guest::Cn991C) => "Hardware CY-239C",
            Profile::ClassWiz(Guest::Cn991F) => "Hardware CY-239F",
            _ if self.uses_x_panel() => "Hardware",
            Profile::Plus("fx-55plus") | Profile::ClassWiz(_) => "",
            Profile::Plus(_) => "Original edition",
        }
    }

    pub fn shared(&self) -> &'static str {
        match self.guest {
            Profile::ClassWiz(Guest::Ex991) => "570 / 991",
            Profile::ClassWiz(Guest::Ex82) => "82 / 85 / 350",
            Profile::ClassWiz(Guest::Cn82) => "82 / 350",
            Profile::Plus("fx-82es-85es-350esplus-2") => "82 / 85 / 350",
            Profile::Plus(id) if id.starts_with("fx-82esplus-") => "82 / 85 / 350",
            Profile::Plus("fx-570es-991esplus-2") => "570 / 991",
            Profile::Plus("fx-115esplus-2" | "fx-991esplusc-2") => "115 / 991 C",
            _ => "",
        }
    }

    pub fn size(&self) -> [f32; 2] {
        if let Some((size, _)) = pack_face(self.id) {
            return size;
        }
        match self.guest {
            Profile::Vintage(id) => vintage_machine::face(id).0.map(f32::from),
            Profile::Graph(id) => crate::graph::face(id).0,
            Profile::Plus(id) if !id.ends_with("-2") => [405., 816.],
            #[cfg(feature = "mono")]
            Profile::Mono("graph85") => [mono::graph85::WIDTH, mono::graph85::HEIGHT],
            #[cfg(feature = "mono")]
            Profile::Mono("9860") => [mono::fx9860::WIDTH, mono::fx9860::HEIGHT],
            Profile::Color { board: "875", .. } => {
                if self.id.starts_with("graph-math-plus") {
                    color::GRAPH_MATH_SIZE
                } else if self.id.starts_with("fx-1au-graph") {
                    color::FX1AU_SIZE
                } else {
                    color::CG100_SIZE
                }
            }
            Profile::Color {
                board: "755A" | "755D" | "755F",
                ..
            } => color::CG20_SIZE,
            Profile::ClassPad(version) if version.starts_with("02.01.") => [452., 1024.],
            Profile::ClassPad("03.10.2000" | "03.10.3000") => [265., 600.],
            Profile::ClassPad(_) => [380., 752.],
            Profile::Color { board, .. } if color_machine::GII_BOARDS.contains(&board) => {
                color::GII_SIZE
            }
            Profile::Color {
                board: "835A" | "837A" | "838A",
                ..
            } => color::GIII_SIZE,
            Profile::Color { .. } => [color::WIDTH, color::HEIGHT],
            Profile::ClassWiz(Guest::Cw991) => ex_panel::cw::SIZE,
            Profile::ClassWiz(Guest::Es570 | Guest::Es82A) => ex_panel::es::SIZE,
            _ if self.uses_x_panel() => ex_panel::regional_x::SIZE,
            Profile::ClassWiz(Guest::CnCw991) => ex_panel::cw::CN_SIZE,
            Profile::ClassWiz(Guest::Ti30xPlus | Guest::Ti30xPrio | Guest::Ti30xPro) => ti::SIZE,
            _ => [ex_panel::WIDTH, ex_panel::HEIGHT],
        }
    }

    /// Height of the real calculator in millimetres, from published sizes. Relatives of a
    /// listed model share its value, so some are off by a few millimetres.
    pub fn height_mm(&self) -> f32 {
        match self.guest {
            Profile::Graph(id) if crate::graph::panel(id) != id => {
                let same = |m: &&Model| m.id == crate::graph::panel(id);
                MODELS.iter().find(same).unwrap().height_mm()
            }
            Profile::Vintage(id) | Profile::Graph(id) => match id {
                "hp-10c" | "hp-11c" | "hp-12c" | "hp-15c" | "hp-16c" => 79.,
                "hp-21" | "hp-22" | "hp-25" | "hp-27" | "hp-29c" => 130.,
                _ if id.starts_with("hp-3") && !id.starts_with("hp-35") && self.is_led() => 141.,
                _ if id.starts_with("hp-41") => 144.,
                _ if id.starts_with("hp-") && self.is_led() => 147.,
                _ if id.starts_with("hp-") => 179.,
                _ if id.starts_with("ti-89") => 188.,
                "ti-85" | "ti-86" => 180.,
                _ if id.starts_with("ti-7") || id.starts_with("ti-8") => 190.,
                "ti-92-plus" => 119.,
                "ti-voyage-200" => 117.,
                "sr-52" | "ti-58" | "ti-58c" | "ti-59" => 163.,
                "ti-datamath" => 139.,
                "sinclair-scientific" => 111.,
                _ => 147.,
            },
            Profile::ClassPad("03.10.2000" | "03.10.3000") => 189.5,
            Profile::ClassPad(_) => 206.,
            Profile::Color { board, .. } if color_machine::GII_BOARDS.contains(&board) => 184.,
            Profile::Color {
                board: "835A" | "837A" | "838A",
                ..
            } => 175.5,
            Profile::Color { .. } => 188.5,
            Profile::ClassWiz(Guest::Ti30xPlus | Guest::Ti30xPrio | Guest::Ti30xPro) => 184.,
            Profile::ClassWiz(Guest::Fx5800) => 163.,
            Profile::ClassWiz(Guest::Cw991 | Guest::CnCw991 | Guest::Es570 | Guest::Es82A) => 162.,
            Profile::ClassWiz(_) => 165.5,
            Profile::Plus(_) => 162.,
            #[cfg(feature = "mono")]
            Profile::Mono(_) => 184.,
        }
    }

    fn is_led(&self) -> bool {
        matches!(self.guest, Profile::Vintage(_))
    }

    pub fn lcd(&self) -> [f32; 4] {
        if let Some((_, lcd)) = pack_face(self.id) {
            return lcd;
        }
        match self.guest {
            Profile::ClassWiz(Guest::Cw991) => ex_panel::cw::LCD,
            Profile::ClassWiz(Guest::Es570 | Guest::Es82A) => ex_panel::es::LCD,
            _ if self.uses_x_panel() => ex_panel::regional_x::LCD,
            Profile::ClassWiz(Guest::CnCw991) => ex_panel::cw::CN_LCD,
            Profile::ClassWiz(Guest::Ti30xPlus | Guest::Ti30xPrio | Guest::Ti30xPro) => ti::LCD,
            Profile::ClassWiz(_) => ex_panel::LCD,
            Profile::Vintage(id) => vintage_machine::face(id).1.map(f32::from),
            Profile::Graph(id) => crate::graph::face(id).1,
            Profile::Plus(id) if id.ends_with("-2") => [126., 256., 384., 128.],
            Profile::Plus(_) => [58., 144., 288., 96.],
            #[cfg(feature = "mono")]
            Profile::Mono("graph85") => mono::graph85::LCD,
            #[cfg(feature = "mono")]
            Profile::Mono("9860") => mono::fx9860::LCD,
            #[cfg(feature = "mono")]
            Profile::Mono(_) => unreachable!("unknown monochrome panel"),
            Profile::Color { board: "875", .. } => {
                if self.id.starts_with("graph-math-plus") {
                    color::GRAPH_MATH_LCD
                } else if self.id.starts_with("fx-1au-graph") {
                    color::FX1AU_LCD
                } else {
                    color::CG100_LCD
                }
            }
            Profile::Color {
                board: "755A" | "755D" | "755F",
                ..
            } => color::CG20_LCD,
            Profile::ClassPad(version) if version.starts_with("02.01.") => [66., 60., 320., 528.],
            Profile::ClassPad("03.10.2000" | "03.10.3000") => [35., 48., 191., 252.],
            Profile::ClassPad(_) => [30., 22., 320., 480.],
            Profile::Color { board, .. } if color_machine::GII_BOARDS.contains(&board) => {
                color::GII_LCD
            }
            Profile::Color {
                board: "835A" | "837A" | "838A",
                ..
            } => color::GIII_LCD,
            Profile::Color { .. } => color::LCD,
        }
    }

    pub fn keys(&self) -> &'static [ex_panel::Key] {
        if let Some(keys) = pack_panel(self.id) {
            return keys;
        }
        static PANELS: LazyLock<Vec<(&str, Vec<ex_panel::Key>)>> = LazyLock::new(|| {
            plus_machine::MODELS
                .lines()
                .skip(1)
                .map(|row| {
                    let id = row.split_once(',').unwrap().0;
                    let keys = plus_machine::keys(id)
                        .map(|k| ex_panel::Key {
                            label: k.label,
                            code: ex_panel::pack(k.code.0, k.code.1),
                            rect: k.rect.map(f32::from),
                        })
                        .collect();
                    (id, keys)
                })
                .chain(vintage_machine::MODELS.lines().skip(1).map(|row| {
                    let id = row.split_once(',').unwrap().0;
                    let keys = vintage_machine::keys(id)
                        .map(|k| ex_panel::Key {
                            label: k.label,
                            code: k.code,
                            rect: k.rect.map(f32::from),
                        })
                        .collect();
                    (id, keys)
                }))
                .collect()
        });
        #[cfg(feature = "mono")]
        static MONO_PANELS: LazyLock<Vec<(&str, Vec<ex_panel::Key>)>> = LazyLock::new(|| {
            [
                ("graph85", mono::graph85::KEYS),
                ("9860", mono::fx9860::KEYS),
            ]
            .into_iter()
            .map(|(id, keys)| {
                let keys = keys
                    .iter()
                    .map(|k| ex_panel::Key {
                        label: k.label,
                        code: mono::pack(k.column, k.row),
                        rect: k.rect,
                    })
                    .collect();
                (id, keys)
            })
            .collect()
        });
        fn color_keys(keys: &[color::Key]) -> Vec<ex_panel::Key> {
            keys.iter()
                .map(|k| ex_panel::Key {
                    label: k.label,
                    code: k.code.into(),
                    rect: k.rect,
                })
                .collect()
        }
        static CLASSPAD_KEYS: LazyLock<Vec<ex_panel::Key>> = LazyLock::new(|| {
            [
                ("7", 45),
                ("8", 37),
                ("9", 21),
                ("÷", 14),
                ("AC", 23),
                ("4", 44),
                ("5", 36),
                ("6", 20),
                ("×", 13),
                ("^", 22),
                ("1", 43),
                ("2", 35),
                ("3", 19),
                ("−", 12),
                ("=", 18),
                ("0", 42),
                (".", 34),
                ("x", 54),
                ("+", 11),
                ("EXE", 10),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (label, code))| ex_panel::Key {
                label,
                code,
                rect: [
                    18. + (i % 5) as f32 * 70.,
                    524. + (i / 5) as f32 * 55.,
                    64.,
                    48.,
                ],
            })
            .collect()
        });
        static CLASSPAD_330_KEYS: LazyLock<Vec<ex_panel::Key>> = LazyLock::new(|| {
            [
                ("Keyboard", 47, [28., 347., 57., 17.]),
                ("OFF", 1, [179., 347., 55., 18.]),
                ("Del", 15, [31., 378., 52., 22.]),
                ("Clear", 23, [180., 380., 53., 21.]),
                ("▲", 41, [104., 358., 52., 22.]),
                ("▼", 38, [104., 400., 52., 22.]),
                ("◀", 30, [90., 380., 40., 20.]),
                ("▶", 31, [132., 380., 40., 20.]),
                ("=", 55, [28., 417., 30., 23.]),
                ("x", 54, [68., 420., 24., 18.]),
                ("y", 46, [101., 419., 27., 20.]),
                ("z", 29, [139., 419., 27., 20.]),
                ("^", 22, [172., 420., 25., 19.]),
                ("÷", 14, [207., 418., 29., 22.]),
                ("(", 53, [32., 451., 23., 23.]),
                ("7", 45, [69., 448., 37., 24.]),
                ("8", 37, [114., 449., 37., 22.]),
                ("9", 21, [159., 449., 37., 22.]),
                ("×", 13, [207., 449., 29., 21.]),
                (")", 52, [32., 481., 23., 23.]),
                ("4", 44, [69., 480., 37., 22.]),
                ("5", 36, [114., 480., 37., 22.]),
                ("6", 20, [159., 480., 37., 22.]),
                ("−", 12, [207., 481., 29., 20.]),
                (",", 51, [36., 516., 18., 20.]),
                ("1", 43, [69., 511., 37., 22.]),
                ("2", 35, [114., 511., 37., 22.]),
                ("3", 19, [159., 511., 37., 22.]),
                ("+", 11, [207., 512., 29., 20.]),
                ("(−)", 50, [30., 544., 29., 23.]),
                ("0", 42, [69., 542., 38., 22.]),
                (".", 34, [114., 542., 37., 22.]),
                ("EXP", 18, [159., 543., 37., 21.]),
                ("EXE", 10, [206., 541., 32., 24.]),
            ]
            .into_iter()
            .map(|(label, code, rect)| ex_panel::Key { label, code, rect })
            .collect()
        });
        static CP400_KEYS: LazyLock<Vec<ex_panel::Key>> = LazyLock::new(|| {
            [
                ("Settings", 25, [56., 594., 52., 44.]),
                ("Menu", 49, [110., 594., 46., 44.]),
                ("Rotate", 9, [302., 594., 46., 44.]),
                ("Keyboard", 47, [54., 670., 88., 36.]),
                ("Shift", 15, [54., 714., 88., 36.]),
                ("↑", 41, [204., 666., 44., 36.]),
                ("↓", 38, [204., 712., 44., 36.]),
                ("←", 30, [152., 689., 44., 36.]),
                ("→", 31, [256., 689., 44., 36.]),
                ("Del", 23, [310., 670., 88., 36.]),
                ("Clear", 1, [310., 714., 88., 36.]),
                ("=", 55, [42., 764., 54., 40.]),
                ("(", 53, [42., 812., 54., 40.]),
                (")", 52, [42., 860., 54., 40.]),
                (",", 51, [42., 908., 54., 40.]),
                ("(−)", 50, [42., 956., 54., 40.]),
                ("x", 54, [104., 764., 55., 40.]),
                ("y", 46, [167., 764., 55., 40.]),
                ("z", 29, [230., 764., 55., 40.]),
                ("^", 22, [293., 764., 55., 40.]),
                ("÷", 14, [356., 764., 54., 40.]),
                ("×", 13, [356., 812., 54., 40.]),
                ("−", 12, [356., 860., 54., 40.]),
                ("+", 11, [356., 908., 54., 40.]),
                ("EXE", 10, [356., 956., 54., 40.]),
                ("1", 43, [104., 908., 76., 40.]),
                ("2", 35, [188., 908., 76., 40.]),
                ("3", 19, [272., 908., 76., 40.]),
                ("4", 44, [104., 860., 76., 40.]),
                ("5", 36, [188., 860., 76., 40.]),
                ("6", 20, [272., 860., 76., 40.]),
                ("7", 45, [104., 812., 76., 40.]),
                ("8", 37, [188., 812., 76., 40.]),
                ("9", 21, [272., 812., 76., 40.]),
                ("0", 42, [104., 956., 76., 40.]),
                (".", 34, [188., 956., 76., 40.]),
                ("EXP", 18, [272., 956., 76., 40.]),
            ]
            .into_iter()
            .map(|(label, code, rect)| ex_panel::Key { label, code, rect })
            .collect()
        });
        static COLOR_KEYS: LazyLock<Vec<ex_panel::Key>> =
            LazyLock::new(|| color_keys(&color::KEYS));
        static CG20_KEYS: LazyLock<Vec<ex_panel::Key>> =
            LazyLock::new(|| color_keys(&color::CG20_KEYS));
        static GIII_KEYS: LazyLock<Vec<ex_panel::Key>> =
            LazyLock::new(|| color_keys(&color::GIII_KEYS));
        static GII_KEYS: LazyLock<Vec<ex_panel::Key>> =
            LazyLock::new(|| color_keys(&color::GII_KEYS));
        static CG100_KEYS: LazyLock<Vec<ex_panel::Key>> =
            LazyLock::new(|| color_keys(&color::CG100_KEYS));
        match self.guest {
            Profile::Color { board: "875", .. } => &CG100_KEYS,
            Profile::Color {
                board: "755A" | "755D" | "755F",
                ..
            } => &CG20_KEYS,
            Profile::ClassPad(version) if version.starts_with("02.01.") => &CP400_KEYS,
            Profile::ClassPad("03.10.2000" | "03.10.3000") => &CLASSPAD_330_KEYS,
            Profile::ClassPad(_) => &CLASSPAD_KEYS,
            Profile::Color { board, .. } if color_machine::GII_BOARDS.contains(&board) => &GII_KEYS,
            Profile::Color {
                board: "835A" | "837A" | "838A",
                ..
            } => &GIII_KEYS,
            Profile::Color { .. } => &COLOR_KEYS,
            _ if self.id == "fx-991cw-ey005a" => &ex_panel::cw::KEYS,
            Profile::ClassWiz(Guest::Cw991) => &ex_panel::cw::KEYS,
            Profile::ClassWiz(Guest::Es570 | Guest::Es82A) => &*ex_panel::es::PANEL,
            _ if self.uses_x_panel() => &*ex_panel::regional_x::PANEL,
            Profile::ClassWiz(Guest::CnCw991) => &*ex_panel::cw::CN_KEYS,
            Profile::ClassWiz(Guest::Ti30xPlus | Guest::Ti30xPrio | Guest::Ti30xPro) => ti::KEYS,
            Profile::ClassWiz(_) => ex_panel::KEYS,
            Profile::Graph(id) => crate::graph::keys(id),
            Profile::Vintage(id) | Profile::Plus(id) => {
                &PANELS.iter().find(|p| p.0 == id).unwrap().1
            }
            #[cfg(feature = "mono")]
            Profile::Mono(id) => &MONO_PANELS.iter().find(|p| p.0 == id).unwrap().1,
        }
    }

    pub fn label(&self, index: usize) -> &'static str {
        if pack_panel(self.id).is_some() {
            return self.keys()[index].label;
        }
        static P1: LazyLock<[ex_panel::Key; 50]> = LazyLock::new(classwiz::p1_keys);
        let Profile::ClassWiz(guest) = self.guest else {
            return self.keys()[index].label;
        };
        match guest {
            Guest::Fx5800 => self.keys()[index].label,
            Guest::Cw991 => ex_panel::cw::KEYS[index].label,
            // The two models with this guest have different faces.
            Guest::CnCw991 => self.keys()[index].label,
            Guest::Ex991 | Guest::La991 => ex_panel::KEYS[index].label,
            Guest::X97SGX if index == 11 => "x!",
            Guest::X991CEX | Guest::X82CEX if index == 23 => "tg",
            Guest::X991DEX
            | Guest::X991CEX
            | Guest::X991EX
            | Guest::XJP700
            | Guest::XJP900
            | Guest::X530AZ => ex_panel::KEYS[index].label,
            Guest::X82EX
            | Guest::X82ARX
            | Guest::X82CEX
            | Guest::X83GTX
            | Guest::X85GTX
            | Guest::X97SGX
            | Guest::Ex82 => P1[index].label,
            Guest::XArDesktop
            | Guest::XCeDesktop
            | Guest::XDeDesktop
            | Guest::XSpDesktop
            | Guest::XRsDesktop
            | Guest::XCollegeB => self.keys()[index].label,
            Guest::Cn82 => regional::P3[index],
            Guest::Cn991 | Guest::Cn991C | Guest::Cn991F => regional::P4[index],
            Guest::Vn580 | Guest::VnDesktop => ex_panel::KEYS[index].label,
            Guest::Es82A if index == 8 => "Abs",
            Guest::Es82A if index == 9 => "x^3",
            Guest::Es570 | Guest::Es82A => self.keys()[index].label,
            Guest::Ti30xPlus | Guest::Ti30xPrio | Guest::Ti30xPro => self.keys()[index].label,
            Guest::College92 | Guest::XCollegeOld => regional::P9[index],
        }
    }
}
