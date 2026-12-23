//! Makes `image-viewer.prsc`, the first version of the Image viewer's resource file: the `MAIN`
//! form, the pictures `HILLS`, `STREET` and `HARBOR`, and their captions.
//!
//! ```sh
//! cargo run -p chassis-image-viewer --example make_resources
//! cargo run -p pushrod-chassis -- generate examples/chassis/image-viewer
//! ```
//!
//! It saves the same widget tree a person builds in Chassis (two buttons, a label and a panel to
//! hold the picture, typed into the inspector) and imports the three pictures in the Images
//! editor, with Pushrod's form writer.  The pictures are drawn here, in flat color, so they carry
//! no license: they are this project's own work.  After this first run the project is maintained
//! in Chassis; do not run it again, because it starts over.  The handler file `src/forms/main.rs`
//! is never touched.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::form::writer::FormWriter;
use pushrod::form::{FormValue, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::paint::TextJustify;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

/// The form's width.
const WIDTH: u32 = 660;
/// The form's height.
const HEIGHT: u32 = 412;
/// The light gray Chassis designs forms on.
const BACKGROUND: Color = Color::RGB(235, 235, 235);

/// A picture drawn with a palette of up to 16 colors, one byte per pixel.
struct Canvas {
    /// The width in pixels.
    w: u32,
    /// The height in pixels.
    h: u32,
    /// The palette index of each pixel, row by row.
    pixels: Vec<u8>,
    /// The palette.
    palette: Vec<[u8; 3]>,
}

impl Canvas {
    /// Creates a canvas filled with palette color 0.
    fn new(w: u32, h: u32, palette: &[[u8; 3]]) -> Self {
        Self {
            w,
            h,
            pixels: vec![0; (w * h) as usize],
            palette: palette.to_vec(),
        }
    }

    /// Colors every pixel for which `inside(x, y)` is true.
    fn paint(
        &mut self,
        color: u8,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        inside: impl Fn(i32, i32) -> bool,
    ) {
        for y in y0.max(0)..y1.min(self.h as i32) {
            for x in x0.max(0)..x1.min(self.w as i32) {
                if inside(x, y) {
                    self.pixels[(y as u32 * self.w + x as u32) as usize] = color;
                }
            }
        }
    }

    /// Fills the rectangle from (`x`, `y`), `w` wide and `h` high.
    fn rect(&mut self, color: u8, x: i32, y: i32, w: i32, h: i32) {
        self.paint(color, x, y, x + w, y + h, |_, _| true);
    }

    /// Fills a circle.
    fn circle(&mut self, color: u8, cx: i32, cy: i32, r: i32) {
        self.paint(color, cx - r, cy - r, cx + r + 1, cy + r + 1, |x, y| {
            (x - cx).pow(2) + (y - cy).pow(2) <= r * r
        });
    }

    /// Fills a triangle.
    fn triangle(&mut self, color: u8, a: (i32, i32), b: (i32, i32), c: (i32, i32)) {
        let edge = |p: (i32, i32), q: (i32, i32), x: i32, y: i32| {
            (q.0 - p.0) as i64 * (y - p.1) as i64 - (q.1 - p.1) as i64 * (x - p.0) as i64
        };
        let (x0, x1) = (a.0.min(b.0).min(c.0), a.0.max(b.0).max(c.0) + 1);
        let (y0, y1) = (a.1.min(b.1).min(c.1), a.1.max(b.1).max(c.1) + 1);

        self.paint(color, x0, y0, x1, y1, |x, y| {
            let (d1, d2, d3) = (edge(a, b, x, y), edge(b, c, x, y), edge(c, a, x, y));

            (d1 >= 0 && d2 >= 0 && d3 >= 0) || (d1 <= 0 && d2 <= 0 && d3 <= 0)
        });
    }

    /// Encodes the canvas as an indexed-color PNG file.
    fn png(&self) -> Vec<u8> {
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut header = Vec::new();

        header.extend_from_slice(&self.w.to_be_bytes());
        header.extend_from_slice(&self.h.to_be_bytes());
        header.extend_from_slice(&[8, 3, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &header);
        chunk(&mut out, b"PLTE", &self.palette.concat());

        // Every row starts with filter type 0 (none).
        let mut raw = Vec::with_capacity(((self.w + 1) * self.h) as usize);

        for row in self.pixels.chunks(self.w as usize) {
            raw.push(0);
            raw.extend_from_slice(row);
        }

        chunk(&mut out, b"IDAT", &zlib(&raw));
        chunk(&mut out, b"IEND", &[]);
        out
    }
}

/// Appends a PNG chunk: length, type, data, and the CRC of the type and data.
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);

    let mut crc = 0xFFFF_FFFFu32;

    for byte in kind.iter().chain(data) {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }

    out.extend_from_slice(&(!crc).to_be_bytes());
}

/// Writes bits into a stream, least significant bit first, as deflate wants.
struct Bits {
    /// The bytes written so far.
    bytes: Vec<u8>,
    /// How many bits of the last byte are used.
    used: u32,
}

impl Bits {
    /// Writes the low `count` bits of `value`, least significant first.
    fn put(&mut self, value: u32, count: u32) {
        for i in 0..count {
            if self.used == 0 {
                self.bytes.push(0);
            }

            let last = self.bytes.len() - 1;

            self.bytes[last] |= (((value >> i) & 1) as u8) << self.used;
            self.used = (self.used + 1) % 8;
        }
    }

    /// Writes a Huffman code of `count` bits, most significant bit first.
    fn code(&mut self, value: u32, count: u32) {
        for i in (0..count).rev() {
            self.put((value >> i) & 1, 1);
        }
    }

    /// Writes a literal or length symbol with deflate's fixed Huffman code.
    fn symbol(&mut self, symbol: u32) {
        match symbol {
            0..=143 => self.code(0x30 + symbol, 8),
            144..=255 => self.code(0x190 + symbol - 144, 9),
            256..=279 => self.code(symbol - 256, 7),
            _ => self.code(0xC0 + symbol - 280, 8),
        }
    }
}

/// Compresses bytes into a zlib stream: fixed Huffman codes, with runs of one byte written as a
/// match at distance 1.  The flat-colored pictures are mostly runs, so this is small.
fn zlib(raw: &[u8]) -> Vec<u8> {
    const BASE: [u32; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const EXTRA: [u32; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];

    let mut bits = Bits {
        bytes: vec![0x78, 0x01],
        used: 0,
    };

    // One final block, fixed Huffman codes.
    bits.put(1, 1);
    bits.put(1, 2);

    let mut i = 0;

    while i < raw.len() {
        let mut run = 1;

        while i + run < raw.len() && raw[i + run] == raw[i] {
            run += 1;
        }

        bits.symbol(raw[i] as u32);

        let mut left = run - 1;

        while left > 0 {
            if left < 3 {
                for _ in 0..left {
                    bits.symbol(raw[i] as u32);
                }
                break;
            }

            let length = left.min(258) as u32;
            let index = BASE.iter().rposition(|base| *base <= length).unwrap();

            bits.symbol(257 + index as u32);
            bits.put(length - BASE[index], EXTRA[index]);
            // Distance 1 is code 0, five bits.
            bits.code(0, 5);
            left -= length as usize;
        }

        i += run;
    }

    bits.symbol(256);

    let mut out = bits.bytes;
    let (mut a, mut b) = (1u32, 0u32);

    for byte in raw {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }

    out.extend_from_slice(&((b << 16) | a).to_be_bytes());
    out
}

/// Draws Hills: a sun over a green hill, a meadow, and a cabin below the fold.  600 by 520.
fn hills() -> Vec<u8> {
    let mut c = Canvas::new(
        600,
        520,
        &[
            [122, 160, 203],
            [240, 208, 90],
            [70, 120, 70],
            [50, 100, 60],
            [130, 80, 50],
            [200, 60, 50],
        ],
    );

    c.circle(1, 450, 110, 55);
    c.triangle(2, (240, 150), (-60, 330), (540, 330));
    c.rect(3, 0, 330, 600, 190);
    c.rect(4, 250, 410, 110, 70);
    c.triangle(5, (235, 410), (375, 410), (305, 360));
    c.rect(1, 290, 430, 30, 50);
    c.png()
}

/// Draws Street: buildings at dusk with lit windows, above a road.  600 by 640.
fn street() -> Vec<u8> {
    let mut c = Canvas::new(
        600,
        640,
        &[
            [64, 70, 110],
            [100, 100, 110],
            [80, 80, 90],
            [240, 208, 90],
            [50, 50, 55],
            [220, 220, 220],
        ],
    );

    for (n, (x, top, w)) in [
        (20, 120, 160),
        (200, 60, 140),
        (360, 180, 120),
        (500, 100, 100),
    ]
    .into_iter()
    .enumerate()
    {
        c.rect(1 + (n as u8 % 2), x, top, w, 500 - top);

        for row in 0..((500 - top - 40) / 50) {
            for column in 0..((w - 20) / 40) {
                c.rect(3, x + 14 + column * 40, top + 20 + row * 50, 20, 28);
            }
        }
    }

    c.rect(4, 0, 500, 600, 140);

    for dash in 0..6 {
        c.rect(5, 20 + dash * 100, 560, 60, 8);
    }

    c.png()
}

/// Draws Harbor: sailboats on the water under a pale sky.  640 by 480.
fn harbor() -> Vec<u8> {
    let mut c = Canvas::new(
        640,
        480,
        &[
            [170, 205, 230],
            [40, 100, 150],
            [250, 250, 250],
            [200, 60, 50],
            [110, 80, 50],
            [240, 208, 90],
        ],
    );

    c.rect(1, 0, 260, 640, 220);
    c.circle(5, 540, 90, 40);

    for (x, y) in [(90, 250), (300, 300), (470, 240)] {
        c.rect(4, x + 58, y - 150, 5, 150);
        c.triangle(2, (x + 54, y - 150), (x + 54, y - 20), (x - 20, y - 20));
        c.triangle(2, (x + 68, y - 130), (x + 68, y - 20), (x + 120, y - 20));
        c.triangle(3, (x - 20, y), (x + 140, y), (x + 110, y + 40));
        c.rect(3, x - 20, y - 10, 160, 12);
    }

    c.png()
}

/// Writes the resource file next to the project's `Cargo.toml`.
fn main() {
    let mut cache = WidgetCache::new();
    let mut root = Panel::new();

    root.set_size(size(WIDTH, HEIGHT));
    root.set_color(BACKGROUND);

    let root = cache.add(Box::new(root));

    let previous = cache.add_child(
        root,
        Box::new(Button::new("Previous").at(16, 15).size(135, 38)),
    );
    let next = cache.add_child(
        root,
        Box::new(Button::new("Next").at(160, 15).size(105, 38)),
    );
    let caption = cache.add_child(
        root,
        Box::new(
            Text::new("Hills at sunrise  (1 of 3)")
                .at(290, 15)
                .size(340, 38)
                .justify(TextJustify::Left),
        ),
    );
    // The black panel is the viewport's border; the application puts the scrollable container
    // inside it, because a Container is built in code.
    let mut border = Panel::new().at(16, 70).size(625, 315);

    border.set_color(Color::RGB(0, 0, 0));

    let viewport = cache.add_child(root, Box::new(border));

    let mut out = FormWriter::new();

    pushrod_widgets::register_form_types(&mut out);

    let numbers = out
        .add_form("Main", &cache, root)
        .expect("the form is valid");

    out.add_symbol(SymbolKind::Id, numbers[&previous], "PREVIOUS");
    out.add_symbol(SymbolKind::Id, numbers[&next], "NEXT");
    out.add_symbol(SymbolKind::Id, numbers[&caption], "CAPTION");
    out.add_symbol(SymbolKind::Id, numbers[&viewport], "VIEWPORT");

    let mut file = out.file().clone();

    for (name, bytes) in [
        ("HILLS", hills()),
        ("STREET", street()),
        ("HARBOR", harbor()),
    ] {
        file.resources
            .images
            .add(name, bytes)
            .expect("the image is new");
    }

    let strings = &mut file.resources.strings;
    let first = strings
        .add("CAPTION_HILLS", "Hills at sunrise".to_string())
        .expect("the string is new");

    strings
        .add("CAPTION_STREET", "Street at dusk".to_string())
        .expect("the string is new");
    strings
        .add("CAPTION_HARBOR", "Harbor at noon".to_string())
        .expect("the string is new");

    // The caption starts with the first picture's caption string.
    let record = &mut file.objects[numbers[&caption] as usize];

    for property in &mut record.properties {
        if let Property::Named { name, value } = property
            && name == "text"
        {
            *value = FormValue::String(first);
        }
    }

    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/image-viewer.prsc"),
        file.to_bytes().expect("the resource file is valid"),
    )
    .expect("the resource file can be written");
}
