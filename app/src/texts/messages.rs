//! The messages of the app in Persian. The app writes them in English, also for
//! the `barchasb` command; here each one is found again by its words. A test reads
//! the source of the app and fails if a message is missing here.

use std::sync::LazyLock;

use barchasb::numbers::to_persian_digits;
use regex::{Captures, Regex};

/// `{name}` on the left is any text. On the right it stands for that text:
/// `{name}` as it is, `{name#}` with Persian digits, and `{name!}` is a message
/// itself. The first line that fits is used, so the special ones come first.
const MESSAGES: &[(&str, &str)] = &[
    // Files
    (
        "Could not read the list: the file is broken.",
        "لیست خوانده نشد: فایل خراب است.",
    ),
    (
        "Could not read the list: {error}",
        "لیست خوانده نشد: {error!}",
    ),
    (
        "Could not write the list: {error}",
        "لیست نوشته نشد: {error!}",
    ),
    (
        "Could not write the label: {error}",
        "برچسب نوشته نشد: {error!}",
    ),
    (
        "Could not read {path}: {error}",
        "{path} خوانده نشد: {error!}",
    ),
    (
        "Could not save {path}: {error}",
        "{path} ذخیره نشد: {error!}",
    ),
    ("Could not open {page}.", "{page} باز نشد."),
    (
        "Could not delete {path}: {error}",
        "{path} حذف نشد: {error!}",
    ),
    (
        "There is no design with this name.",
        "طرحی با این نام وجود ندارد.",
    ),
    (
        "The name of a design must not be empty, begin with a point or hold a slash (/).",
        "نام طرح نباید خالی باشد، با نقطه شروع شود یا / داشته باشد.",
    ),
    (
        "The label file is not valid: {error}",
        "فایل برچسب درست نیست: {error!}",
    ),
    (
        "it is not a file of Barchasb.",
        "این فایل برنامهٔ برچسب نیست.",
    ),
    (
        "{name} is missing or damaged. ({error})",
        "{name} در آن نیست یا خراب است. ({error})",
    ),
    (
        "The label file is too big.",
        "فایل برچسب بیش از حد بزرگ است.",
    ),
    (
        "This label was made with a newer Barchasb. Get the newest version to open it.",
        "این برچسب با نسخهٔ تازه‌تری از برنامه ساخته شده است. برای باز کردنش تازه‌ترین نسخه را بگیرید.",
    ),
    (
        "The copied objects are not valid: {error}",
        "چیزهای کپی‌شده درست نیست: {error!}",
    ),
    (
        "The list must be a CSV or Excel file.",
        "لیست باید یک فایل CSV یا Excel باشد.",
    ),
    (
        "The list is not UTF-8 text. Save it as \"CSV UTF-8\".",
        "نوشته‌های لیست UTF-8 نیست. آن را در Excel به شکل «CSV UTF-8» ذخیره کنید.",
    ),
    (
        "the quotes (\") on line {line} are wrong, so rows could get lost.",
        "علامت‌های نقل قول (\") در خط {line#} درست نیست و ممکن است ردیف‌هایی گم شود.",
    ),
    (
        "The list has no sheet \"{name}\".",
        "لیست برگه‌ای به نام «{name}» ندارد.",
    ),
    ("The list has no sheet.", "لیست هیچ برگه‌ای ندارد."),
    ("The list has no row {row}.", "لیست ردیف {row#} ندارد."),
    (
        "A list can only be saved as a .csv, .tsv or .txt file.",
        "لیست فقط به شکل فایل csv، tsv یا txt ذخیره می‌شود.",
    ),
    (
        "The list was changed by another program. Nothing was saved. Read the list again.",
        "برنامهٔ دیگری لیست را تغییر داده است. چیزی ذخیره نشد. لیست را دوباره بخوانید.",
    ),
    (
        "The file {path} has a picture that is not a PNG, JPEG, BMP, GIF, WebP or SVG file.",
        "فایل {path} تصویر PNG، JPEG، BMP، GIF، WebP یا SVG نیست.",
    ),
    (
        "The file {path} has an SVG picture with text in it. Save it with the text as paths.",
        "فایل {path} نوشته دارد. آن را طوری ذخیره کنید که نوشته به شکل (path) تبدیل شود.",
    ),
    (
        "The file {path} has a damaged or too big picture. ({error})",
        "تصویر فایل {path} خراب یا بیش از حد بزرگ است. ({error})",
    ),
    ("The file {path} {problem}", "فایل {path} {problem!}"),
    (
        "No such file or directory (os error 2)",
        "چنین فایل یا پوشه‌ای وجود ندارد",
    ),
    ("Permission denied (os error 13)", "اجازهٔ این کار را ندارید"),
    ("Is a directory (os error 21)", "این یک پوشه است، نه فایل"),
    ("No space left on device (os error 28)", "دیسک پر است"),
    (
        "Read-only file system (os error 30)",
        "روی این دیسک نمی‌شود نوشت",
    ),
    // The label
    (
        "The label rotation must be 0, 90, 180 or 270.",
        "چرخش برچسب باید ۰، ۹۰، ۱۸۰ یا ۲۷۰ باشد.",
    ),
    (
        "The label width must be more than 0 and at most {widest} mm.",
        "عرض برچسب باید بیشتر از ۰ و حداکثر {widest#} میلی‌متر باشد.",
    ),
    (
        "The label height must be more than 0 and at most {highest} mm.",
        "ارتفاع برچسب باید بیشتر از ۰ و حداکثر {highest#} میلی‌متر باشد.",
    ),
    (
        "The gap must be 0 mm or more.",
        "فاصلهٔ دو برچسب باید ۰ میلی‌متر یا بیشتر باشد.",
    ),
    (
        "The column \"{name}\" must have decimals from 0 to {most}.",
        "تعداد رقم اعشار ستون «{name}» باید از ۰ تا {most#} باشد.",
    ),
    (
        "The label is smaller than one dot. Make it wider or higher.",
        "برچسب از یک نقطه هم کوچک‌تر است. آن را بزرگ‌تر کنید.",
    ),
    (
        "Object {number} ({kind}) {problem}",
        "مورد {number#} ({kind!}) {problem!}",
    ),
    ("text", "متن"),
    ("code128", "بارکد Code 128"),
    ("qr", "کد QR"),
    ("ean13", "بارکد EAN-13"),
    ("upc_a", "بارکد UPC-A"),
    ("upc_e", "بارکد UPC-E"),
    ("ean8", "بارکد EAN-8"),
    ("isbn", "بارکد ISBN"),
    ("itf14", "بارکد ITF-14"),
    ("code39", "بارکد Code 39"),
    ("code93", "بارکد Code 93"),
    ("codabar", "بارکد Codabar"),
    ("data_matrix", "کد Data Matrix"),
    ("pdf417", "کد PDF417"),
    ("aztec", "کد Aztec"),
    ("gs1_128", "بارکد GS1-128"),
    ("gs1_data_matrix", "کد GS1 Data Matrix"),
    ("databar_omni", "بارکد DataBar Omni"),
    ("databar_stacked", "بارکد DataBar Stacked"),
    ("databar_stacked_omni", "بارکد DataBar Stacked Omni"),
    ("databar_limited", "بارکد DataBar Limited"),
    ("databar_expanded", "بارکد DataBar Expanded"),
    ("databar_expanded_stacked", "بارکد DataBar Expanded Stacked"),
    ("rectangle", "مستطیل"),
    ("ellipse", "بیضی"),
    ("line", "خط"),
    ("image", "تصویر"),
    // Printing
    ("Row {row}: {problem}", "ردیف {row#}: {problem!}"),
    (
        "The number of copies must be a whole number of 1 or more.",
        "تعداد باید یک عدد کامل و حداقل ۱ باشد.",
    ),
    (
        "At most {most} labels can be printed at once, not {total}.",
        "در هر بار حداکثر {most#} برچسب چاپ می‌شود، نه {total#} تا.",
    ),
    (
        "Could not run the lpstat program: {error}",
        "برنامهٔ lpstat اجرا نشد: {error!}",
    ),
    (
        "Could not run the lp program: {error}",
        "برنامهٔ lp اجرا نشد: {error!}",
    ),
    (
        "Could not list the printers ({status}): {error}",
        "چاپگرها پیدا نشدند ({status}): {error}",
    ),
    (
        "Printing failed ({status}): {error}",
        "چاپ انجام نشد ({status}): {error}",
    ),
    (
        "Could not send the label to lp: {error}",
        "برچسب به lp فرستاده نشد: {error!}",
    ),
    ("The printer name is empty.", "نام چاپگر خالی است."),
    (
        "Could not make the PNG picture: {error}",
        "تصویر PNG ساخته نشد: {error}",
    ),
    ("{today} is not a date.", "{today} تاریخ نیست."),
    ("The home folder was not found.", "پوشهٔ کاربر پیدا نشد."),
    (
        "The printer settings in {path} are not valid: {error}",
        "تنظیمات چاپگرها در {path} درست نیست: {error!}",
    ),
    (
        "The darkness must be from 0 to 15.",
        "پررنگی باید از ۰ تا ۱۵ باشد.",
    ),
    (
        "The speed must be from 1 to 14 inches per second.",
        "سرعت باید از ۱ تا ۱۴ اینچ در ثانیه باشد.",
    ),
    (
        "The shift must be from -10 to 10 mm.",
        "جابه‌جایی باید از \u{2066}-۱۰\u{2069} تا ۱۰ میلی‌متر باشد.",
    ),
    // About one object: they go on after its name, "This QR code has no data."
    ("has no data.", "محتوایی ندارد."),
    (
        "has characters that Code 128 cannot hold. Use only English letters, digits and signs, or a QR code.",
        "حرف‌هایی دارد که در Code 128 جا نمی‌گیرد. فقط از حروف انگلیسی، رقم و علامت استفاده کنید، یا یک کد QR بگذارید.",
    ),
    (
        "has characters that {code} cannot hold.",
        "نویسه‌هایی دارد که در {code} جا نمی‌گیرد.",
    ),
    (
        "is too wide for its box. Make the box wider.",
        "در کادرش جا نمی‌شود. کادر را پهن‌تر کنید.",
    ),
    (
        "is too low to scan. Make the box higher.",
        "آن‌قدر کوتاه است که خوانده نمی‌شود. کادر را بلندتر کنید.",
    ),
    (
        "is too big for its box. Make the box bigger.",
        "در کادرش جا نمی‌شود. کادر را بزرگ‌تر کنید.",
    ),
    (
        "could not be made. It may have too much data. ({error})",
        "ساخته نشد. شاید محتوایش زیاد است. ({error!})",
    ),
    ("more than {most} bytes", "بیش از {most#} بایت"),
    (
        "needs {wanted} digits, but the list gives {found}. Excel drops a 0 in front: store the column as text.",
        "باید {wanted#} رقم داشته باشد، ولی در لیست {found#} رقم است. Excel صفرِ اول را حذف می‌کند: ستون را به شکل متن ذخیره کنید.",
    ),
    (
        "needs {short} or {long} digits.",
        "باید {short#} یا {long#} رقم داشته باشد.",
    ),
    ("needs {wanted} digits.", "باید {wanted#} رقم داشته باشد."),
    ("must start with 0 or 1.", "باید با ۰ یا ۱ شروع شود."),
    (
        "must be written as (01)09506000134352(10)ABC.",
        "باید به این شکل نوشته شود: \u{2066}(01)09506000134352(10)ABC\u{2069}",
    ),
    (
        "has wrong GS1 data. ({issue})",
        "داده‌های GS1 اشتباهی دارد. ({issue})",
    ),
    (
        "holds at most {most} characters.",
        "حداکثر {most#} نویسه جا دارد.",
    ),
    (
        "is not an ISBN. It has 10 digits, or 13 that start with 978 or 979.",
        "شابک نیست. شابک ۱۰ رقم دارد، یا ۱۳ رقم که با ۹۷۸ یا ۹۷۹ شروع می‌شود.",
    ),
    (
        "has a wrong last digit. It should be {check}.",
        "رقم آخرش اشتباه است. رقم درست {check#} است.",
    ),
    (
        "has a wrong value: {error}.",
        "مقدار اشتباهی دارد: {error!}.",
    ),
    (
        "needs the column \"{name}\", which the list does not have.",
        "به ستون «{name}» نیاز دارد، ولی لیست این ستون را ندارد.",
    ),
    ("has no picture.", "تصویری ندارد."),
    (
        "has a picture that is not a PNG, JPEG, BMP, GIF, WebP or SVG file.",
        "فایل PNG، JPEG، BMP، GIF، WebP یا SVG نیست.",
    ),
    (
        "has an SVG picture with text in it. Save it with the text as paths.",
        "نوشته دارد. آن را طوری ذخیره کنید که نوشته به شکل (path) تبدیل شود.",
    ),
    (
        "needs the picture {path}, which cannot be read: {error}",
        "به تصویر {path} نیاز دارد که خوانده نمی‌شود: {error!}",
    ),
    (
        "needs a row of a list for its picture.",
        "برای تصویرش به یک ردیف از لیست نیاز دارد.",
    ),
    (
        "has a damaged or too big picture. ({error})",
        "خراب یا بیش از حد بزرگ است. ({error})",
    ),
    ("is partly outside the label.", "از برچسب بیرون زده است."),
    (
        "must have a width and a height above 0.",
        "باید عرض و ارتفاع بیشتر از ۰ داشته باشد.",
    ),
    (
        "is bigger than the biggest label.",
        "از بزرگ‌ترین برچسب هم بزرگ‌تر است.",
    ),
    (
        "must have a rotation of 0, 90, 180 or 270.",
        "باید چرخش ۰، ۹۰، ۱۸۰ یا ۲۷۰ داشته باشد.",
    ),
    (
        "must have a size_pt above 0.",
        "باید اندازهٔ بیشتر از ۰ داشته باشد.",
    ),
    (
        "must have a value_size_pt above 0.",
        "باید اندازهٔ نوشته‌اش بیشتر از ۰ باشد.",
    ),
    (
        "must have a weight from 100 to 900.",
        "باید وزن قلم ۱۰۰ تا ۹۰۰ داشته باشد.",
    ),
    (
        "must have a line_spacing from 0.5 to 3.",
        "باید فاصلهٔ خط‌های ۰٫۵ تا ۳ داشته باشد.",
    ),
    (
        "must have a lightness from -100 to 100.",
        "باید روشنی \u{2066}-۱۰۰\u{2069} تا ۱۰۰ داشته باشد.",
    ),
    (
        "must have a detail from 0 to 100.",
        "باید جزئیات ۰ تا ۱۰۰ داشته باشد.",
    ),
    (
        "must have a corner_mm of 0 or more.",
        "باید گردی گوشهٔ ۰ یا بیشتر داشته باشد.",
    ),
    (
        "must have a line_mm above 0.",
        "باید خطی کلفت‌تر از ۰ داشته باشد.",
    ),
    (
        "needs the font \"{font}\", which is not available.",
        "به فونت «{font}» نیاز دارد که روی این کامپیوتر نیست.",
    ),
    (
        "does not fit in its box, even at {size} pt. Make the box bigger.",
        "حتی با اندازهٔ {size#} هم در کادرش جا نمی‌شود. کادر را بزرگ‌تر کنید.",
    ),
    // Columns and formulas
    (
        "{name} cannot use itself",
        "{name} نمی‌تواند از خودش استفاده کند",
    ),
    (
        "\"{name}\" comes after this column, so it cannot be used",
        "«{name}» بعد از این ستون است و نمی‌شود از آن استفاده کرد",
    ),
    (
        "there is no column \"{name}\"",
        "ستونی به نام «{name}» وجود ندارد",
    ),
    (
        "{name} has the Excel error {error}",
        "{name} خطای Excel دارد: {error}",
    ),
    (
        "\"{rest}\" in the formula is not understood",
        "«{rest}» در فرمول معنی ندارد",
    ),
    (
        "\"{text}\" in {name} is not a number",
        "«{text}» در {name} عدد نیست",
    ),
    (
        "\"{text}\" in {name} is not a date",
        "«{text}» در {name} تاریخ نیست",
    ),
    ("\"{text}\" is not a number", "«{text}» عدد نیست"),
    ("\"{text}\" is not a date", "«{text}» تاریخ نیست"),
    ("a {sign} is missing", "یک {sign} کم است"),
    ("a number is too big", "یک عدد بیش از حد بزرگ است"),
    (
        "a date is not in the years 1300 to 1500",
        "یک تاریخ بین سال‌های ۱۳۰۰ تا ۱۵۰۰ نیست",
    ),
    (
        "two dates cannot be added",
        "دو تاریخ را نمی‌شود با هم جمع کرد",
    ),
    (
        "a date cannot be taken from a number",
        "تاریخ را نمی‌شود از عدد کم کرد",
    ),
    ("a number is divided by 0", "عددی بر ۰ تقسیم شده است"),
    (
        "the formula has too many brackets",
        "فرمول پرانتزهای زیادی دارد",
    ),
    ("the formula is not complete", "فرمول کامل نیست"),
    (
        "there is no function \"{name}\". A column is written as {name}",
        "تابعی به نام «{name}» وجود ندارد. نام ستون را داخل { } بنویسید",
    ),
    ("{column} is empty", "{column} خالی است"),
];

/// A name or value that keeps its own direction, so that an English file name
/// does not mix up the Persian words around it.
pub fn isolated(text: &str) -> String {
    // The right-to-left mark at the front keeps a sentence that starts with an
    // English name from being laid out from the left.
    format!("\u{200f}\u{2068}{text}\u{2069}")
}

/// A `{name}` of a message, with `!` or `#` after the name in Persian.
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{(\w+)([!#]?)\}").unwrap());

struct Message {
    /// Finds the English message, with one group for each name.
    pattern: Regex,
    names: Vec<&'static str>,
    persian: &'static str,
}

static PATTERNS: LazyLock<Vec<Message>> = LazyLock::new(|| {
    MESSAGES
        .iter()
        .map(|&(english, persian)| {
            let mut pattern = String::from("^");
            let mut names = Vec::new();
            let mut end_of_name = 0;
            for found in NAME.captures_iter(english) {
                let whole = found.get(0).unwrap();
                pattern += &regex::escape(&english[end_of_name..whole.start()]);
                pattern += "((?s:.*?))";
                names.push(found.get(1).unwrap().as_str());
                end_of_name = whole.end();
            }
            pattern += &regex::escape(&english[end_of_name..]);
            pattern += "$";
            Message {
                pattern: Regex::new(&pattern).unwrap(),
                names,
                persian,
            }
        })
        .collect()
});

fn find(message: &str) -> Option<String> {
    PATTERNS.iter().find_map(|known| {
        let found = known.pattern.captures(message)?;
        let persian = NAME.replace_all(known.persian, |part: &Captures| {
            let place = known.names.iter().position(|name| *name == &part[1]);
            // The first group of a capture is the whole message.
            let text = &found[place.unwrap() + 1];
            match &part[2] {
                "#" => to_persian_digits(text),
                "!" => in_persian(text),
                _ => isolated(text),
            }
        });
        Some(persian.into_owned())
    })
}

/// A message that is not known, such as one of the system, stays as it is.
pub fn in_persian(message: &str) -> String {
    find(message).unwrap_or_else(|| isolated(message))
}
