//! Every text of the window in Persian.

use std::fmt::Display;

use barchasb::numbers::to_persian_digits;
use nsh_core::prelude::LayoutDirection;

use super::messages::{in_persian, isolated};
use super::*;
use crate::grid::{STEPS_IN, STEPS_MM};
use crate::unit;

/// A key, which stays in one piece inside the brackets.
macro_rules! key {
    ($name:literal) => {
        concat!("(\u{2066}", $name, "\u{2069})")
    };
}

/// The names as they stand inside a sentence.
fn name_in_sentence(kind: ObjectType) -> &'static str {
    match kind {
        ObjectType::Code128 => "بارکد Code 128",
        ObjectType::Ean13 => "بارکد EAN-13",
        ObjectType::Barcode => "بارکد",
        other => (PERSIAN.object_names)(other),
    }
}

fn number(number: &dyn Display) -> String {
    to_persian_digits(&number.to_string())
}

fn rows(count: usize) -> String {
    format!("{} ردیف", number(&count))
}

pub static PERSIAN: Texts = Texts {
    direction: LayoutDirection::Rtl,
    other_language: "English",
    number,
    with_unit: |name, unit| match unit {
        Unit::Mm => format!("{name} (میلی‌متر)"),
        Unit::Inch => format!("{name} (اینچ)"),
    },
    message: in_persian,
    close: "بستن",
    object_names: |kind| match kind {
        ObjectType::Text => "متن",
        ObjectType::Code128 => "Code 128",
        ObjectType::Qr => "کد QR",
        ObjectType::Ean13 => "EAN-13",
        ObjectType::Barcode => "کدهای دیگر",
        ObjectType::Rectangle => "مستطیل",
        ObjectType::Ellipse => "بیضی",
        ObjectType::Line => "خط",
        ObjectType::Image => "تصویر",
    },
    object_error: |kind, message| format!("این {} {}", name_in_sentence(kind), in_persian(message)),
    new_text: "متن",
    canvas: Canvas {
        out_of_printer: "خروجی چاپگر",
    },
    top_bar: TopBar {
        new: concat!("برچسب جدید ", key!("Ctrl+N")),
        open: concat!("باز کردن ", key!("Ctrl+O")),
        recent: "فایل‌های اخیر",
        save: concat!("ذخیره ", key!("Ctrl+S")),
        save_as: "ذخیره با نام دیگر",
        save_as_file: concat!("ذخیره با نام دیگر… ", key!("Ctrl+Shift+S")),
        save_as_design: "ذخیره به‌عنوان طرح…",
        undo: concat!("برگرداندن آخرین کار ", key!("Ctrl+Z")),
        redo: concat!("انجام دوبارهٔ کار ", key!("Ctrl+Shift+Z")),
        zoom_in: concat!("بزرگ‌تر دیدن ", key!("Ctrl++")),
        zoom_out: concat!("کوچک‌تر دیدن ", key!("Ctrl+-")),
        fit: concat!("هم‌اندازهٔ پنجره ", key!("Ctrl+0")),
        zoom: |percent| format!("{}٪", number(&percent)),
        grid: "شبکه",
        grid_size: "اندازهٔ شبکه",
        grid_step: |step, unit| match unit {
            Unit::Mm => format!("{} میلی‌متر", number(&STEPS_MM[step])),
            Unit::Inch => {
                let (top, bottom) = STEPS_IN[step];
                format!("{}/{} اینچ", number(&top), number(&bottom))
            }
        },
        light_theme: "حالت روشن",
        dark_theme: "حالت تیره",
        list: "لیست",
        list_hint: concat!("لیست ", key!("Ctrl+L")),
        print: "چاپ",
        print_hint: concat!("چاپ ", key!("Ctrl+P")),
        newer_release: |version| format!("دریافت {}", isolated(version)),
        newer_release_hint: |version| {
            format!(
                "نسخهٔ {} برچسب منتشر شده است. صفحهٔ آن را باز کنید",
                isolated(version)
            )
        },
        untitled: "بدون نام",
        unsaved: "تغییرات ذخیره نشده است",
    },
    add_bar: |kind| format!("افزودن {}", name_in_sentence(kind)),
    new_label: NewLabel {
        title: "برچسب جدید",
        own_sizes: "اندازه‌های من",
        common_sizes: "اندازه‌های رایج",
        measure: "برچسب خود را اندازه بگیرید: عدد روی جعبه همیشه دقیق نیست.",
        size: |width, height, unit| {
            format!(
                "{} × {}",
                number(&unit::value(width, unit)),
                number(&unit::value(height, unit))
            )
        },
        delete_size: |name| format!("حذف اندازهٔ {}", isolated(name)),
        empty: "خالی",
        designs: |name| match name {
            "price-tag" => Some("برچسب قیمت"),
            "shelf-label" => Some("برچسب قفسه"),
            "food" => Some("مواد غذایی"),
            "address" => Some("برچسب آدرس"),
            "asset-tag" => Some("برچسب اموال"),
            "box-label" => Some("برچسب کارتن"),
            _ => None,
        },
        delete_design: |name| format!("حذف طرح {}", isolated(name)),
        delete_question: |name| format!("طرح «{}» حذف شود؟", isolated(name)),
        delete_body: "دیگر نمی‌شود آن را برگرداند.",
        delete: "حذف",
        cancel: "انصراف",
    },
    naming: Naming {
        size: "ذخیرهٔ این اندازه",
        design: "ذخیره به‌عنوان طرح",
        name: "نام",
        taken: "این نام از قبل هست. قبلی با این یکی عوض می‌شود.",
        cancel: "انصراف",
        save: "ذخیره",
        replace: "جایگزین شود",
    },
    settings: Settings {
        label: "برچسب",
        width: "عرض",
        height: "ارتفاع",
        gap: "فاصلهٔ دو برچسب",
        turn_label: "چرخاندن برچسب",
        save_size: "ذخیرهٔ این اندازه…",
        unit: "واحد",
        mm: "میلی‌متر",
        inch: "اینچ",
        lock_aspect: "قفل نسبت عرض و ارتفاع",
        x: "از چپ",
        y: "از بالا",
        several: |count| format!("{} مورد انتخاب شده", number(&count)),
        group: |count| format!("گروه با {} مورد", number(&count)),
        align_start: "چسباندن به چپ",
        align_centre: "بردن به وسط، از چپ و راست",
        align_end: "چسباندن به راست",
        align_top: "چسباندن به بالا",
        align_middle: "بردن به وسط، از بالا و پایین",
        align_bottom: "چسباندن به پایین",
        rotate: "چرخاندن",
        duplicate: concat!("ساختن یک کپی ", key!("Ctrl+D")),
        to_front: concat!("آوردن به رو ", key!("Ctrl+]")),
        to_back: concat!("بردن به پشت ", key!("Ctrl+[")),
        lock: "قفل کردن",
        unlock: "باز کردن قفل",
        not_printed: "چاپ نشود",
        flip_horizontal: "قرینهٔ افقی",
        flip_vertical: "قرینهٔ عمودی",
        make_group: concat!("گروه کردن ", key!("Ctrl+G")),
        ungroup: concat!("باز کردن گروه ", key!("Ctrl+Shift+G")),
        delete: concat!("حذف ", key!("Del")),
        text: "متن",
        font: "فونت",
        no_font: "فونتی با این نام پیدا نشد.",
        font_missing: |font, instead| {
            format!(
                "فونت «{}» دیگر روی این کامپیوتر نیست. به جای آن، این متن فونت «{}» دارد.",
                isolated(font),
                isolated(instead)
            )
        },
        size: "اندازه (pt)",
        regular: "معمولی",
        bold: "پررنگ",
        italic: "کج",
        underline: "زیرخط",
        line_spacing: "فاصلهٔ خط‌ها",
        text_align: "چینش متن",
        automatic: "خودکار",
        automatic_hint: "فارسی از راست، انگلیسی از چپ",
        left: "چپ‌چین",
        center: "وسط‌چین",
        right: "راست‌چین",
        justify: "هم‌تراز",
        vertical_align: "جای متن در کادر",
        top: "بالا",
        middle: "وسط",
        bottom: "پایین",
        wrap: "شکستن خط",
        wrap_words: "بین کلمه‌ها",
        wrap_letters: "هر جا",
        wrap_none: "فقط با Enter",
        background: "زمینه",
        background_none: "ندارد",
        data: "محتوا",
        show_text: "نوشتن مقدار بارکد",
        kind: "نوع کد",
        kinds: Kinds {
            shop: "فروشگاهی",
            stock: "کارتن و انبار",
            square: "دوبعدی",
            gs1: "GS1",
        },
        value_place: "جای نوشته",
        below: "پایین",
        above: "بالا",
        inside: "داخل",
        see_through: "شفاف",
        white: "سفید",
        black: "سیاه",
        line: "خط",
        corner: "گردی گوشه",
        picture: "تصویر",
        one_picture: "یک تصویر",
        from_list: "از روی لیست",
        picture_file: "فایل (در پوشهٔ لیست)",
        replace_picture: "عوض کردن تصویر",
        style: "سیاه و سفید",
        sharp: "یکدست",
        sharp_hint: "برای لوگو و نقاشی بدون سایه",
        smooth: "نرم",
        smooth_hint: "برای لوگویی که لبه‌هایش دندانه‌دار است",
        dots: "نقطه‌ای",
        dots_hint: "برای عکس و نقاشی سایه‌دار",
        lightness: "روشنی",
        detail: "جزئیات",
        dot_size: "اندازهٔ نقطه‌ها",
        small: "ریز",
        medium: "متوسط",
        large: "درشت",
    },
    files: Files {
        label_files: "فایل‌های برچسب",
        pictures: "تصویرها",
        new_name: "label.barchasb",
        lists: "لیست‌ها",
        problem: "این کار انجام نشد",
        ok: "باشه",
    },
    unsaved: Unsaved {
        title: "تغییرات ذخیره شود؟",
        body: "برچسب تغییراتی دارد که ذخیره نشده است.",
        list_body: "لیست تغییراتی دارد که ذخیره نشده است.",
        both_body: "برچسب و لیست تغییراتی دارند که ذخیره نشده است.",
        save: "ذخیره",
        discard: "ذخیره نشود",
        cancel: "انصراف",
    },
    list: List {
        open: "باز کردن لیست…",
        change: "انتخاب لیست دیگر…",
        read_again: "خواندن دوباره",
        remove: "برداشتن لیست",
        save: "ذخیرهٔ لیست",
        row: "ردیف",
        column: "ستون",
        rows,
        matching_rows: |shown, total| format!("{} از {}", number(&shown), rows(total)),
        search: "جستجو",
        search_hint: "جستجو…",
        clear_search: "پاک کردن جستجو",
        no_matches: "ردیفی پیدا نشد",
        not_saved: "ذخیره نشده",
        no_list: "بدون لیست",
        sheet: "برگه",
        fill: "تمام صفحه",
        back: "نمایش برچسب",
        close: concat!("بستن لیست ", key!("Ctrl+L")),
        height: "ارتفاع لیست",
        tick: |row| format!("تیک زدن ردیف {}", number(&row)),
        cell: |column, row| format!("{}، ردیف {}", isolated(column), number(&row)),
        settings: |column| format!("تنظیمات {}", isolated(column)),
        formula: "با فرمول حساب شده",
        missing: |file, message| {
            format!(
                "لیست این برچسب خوانده نشد: {}. با «انتخاب لیست دیگر…» دوباره آن را انتخاب \
                 کنید. {}",
                isolated(file),
                in_persian(message)
            )
        },
        changed: "لیست تغییر کرده است. دوباره نگاه کنید و بعد چاپ کنید.",
        changed_unsaved: "برنامهٔ دیگری فایل لیست را تغییر داده است و تغییرات خودتان هم ذخیره \
                          نشده است. برای گرفتن مقدارهای جدید «خواندن دوباره» را بزنید. با این \
                          کار تغییرات خودتان از بین می‌رود.",
        unreadable: |file, message| {
            format!("{} خوانده نشد. {}", isolated(file), in_persian(message))
        },
    },
    pager: Pager {
        row: "ردیف",
        of: "از",
        previous: concat!("ردیف قبلی ", key!("Page Up")),
        next: concat!("ردیف بعدی ", key!("Page Down")),
        yellow: |count| format!("{} نیاز به بررسی دارد", rows(count)),
        red: |count| format!("{} قابل چاپ نیست", rows(count)),
    },
    insert: Insert {
        from_list: "درج از لیست",
        other: "درج",
        value: |column| format!("درج {}", isolated(column)),
    },
    column: Column {
        title: |name| format!("ستون «{}»", isolated(name)),
        new_title: "ستون جدید",
        name: "نام",
        show_as: "نمایش به شکل",
        text: "متن",
        number: "عدد",
        date: "تاریخ",
        barcode: "بارکد",
        digits: "رقم‌ها",
        decimals: "تعداد رقم اعشار",
        as_in_list: "مثل لیست",
        thousands: |persian| {
            let number = if persian {
                "۱٬۲۵۰٬۰۰۰"
            } else {
                "1,250,000"
            };
            format!("جدا کردن هزارگان ({number})")
        },
        date_style: "شکل تاریخ",
        formula: "فرمول (خالی: همان مقدار لیست)",
        new_formula: "فرمول (خالی: یک ستون خالی)",
        own_formula: "فرمول",
        removes: "این ستون بدون فرمول حذف می‌شود.",
        becomes: |row, value| {
            let value = if value.is_empty() {
                "خالی".to_string()
            } else {
                isolated(value)
            };
            format!("ردیف {}: {value} می‌شود", number(&row))
        },
        new: |row| format!("ردیف {} می‌شود", number(&row)),
        wrong_name: "نام نمی‌تواند { } یا \" داشته باشد.",
        name_taken: "ستونی با این نام وجود دارد.",
        cancel: "انصراف",
        done: "تأیید",
    },
    print: Print {
        title: "چاپ",
        printer: "چاپگر",
        copies: "تعداد",
        print: "چاپ",
        print_labels: |count| format!("چاپ {} برچسب", number(&count)),
        looking: "در حال پیدا کردن چاپگرها…",
        no_printer: "چاپگری پیدا نشد.",
        look_again: "جستجوی دوباره",
        wrong_copies: "تعداد باید یک عدد کامل از ۱ تا ۹۹۹۹ باشد.",
        too_many: "در هر بار حداکثر ۹۹۹۹ برچسب چاپ می‌شود.",
        fix_first: "اول این را درست کنید:",
        sent: |printer| format!("برای {} فرستاده شد.", isolated(printer)),
        products: "کالاها",
        all: |count| format!("همه ({})", number(&count)),
        current: |row| format!("فقط همین که روی برچسب است (ردیف {})", number(&row)),
        ticked: |count| format!("ردیف‌های تیک‌خورده در لیست ({})", number(&count)),
        typed: "این ردیف‌ها:",
        typed_hint: "۱-۵، ۸",
        wrong_rows: |count| format!("ردیف‌ها را از ۱ تا {} بنویسید، مثل ۱-۵، ۸.", number(&count)),
        of_these: "از این‌ها",
        parity_all: "همه",
        odd: "فرد (۱، ۳، ۵)",
        even: "زوج (۲، ۴، ۶)",
        copies_of_each: "تعداد از هر کدام",
        from_column: "از ستون",
        column: "ستون",
        always: "همیشه",
        order: "ترتیب",
        // Numbers only would else begin from the left.
        together: "\u{200f}۱ ۱ ۲ ۲ ۳ ۳",
        rounds: "\u{200f}۱ ۲ ۳ ۱ ۲ ۳",
        last_first: "اول ردیف آخر",
        summary: |products| format!("{} کالا، ", number(&products)),
        will_be_used: |labels| format!("{} برچسب", number(&labels)),
        used: " مصرف می‌شود",
        checking: |done, total| format!("بررسی {} از {}…", number(&done), number(&total)),
        must_fix: |rows| format!("اول باید {rows} درست شود."),
        row_names: |rows| {
            let names: Vec<String> = rows.iter().take(5).map(|row| number(row)).collect();
            let names = names.join("، ");
            if rows.len() > 5 {
                format!("ردیف‌های {names} و {} ردیف دیگر", number(&(rows.len() - 5)))
            } else if rows.len() == 1 {
                format!("ردیف {names}")
            } else {
                format!("ردیف‌های {names}")
            }
        },
        bad_copies: |row| format!("ردیف {}: تعداد، عدد کامل نیست.", number(&row)),
        filter_all: |count| format!("همه {}", number(&count)),
        filter_problems: |count| format!("مشکل‌دار {}", number(&count)),
        must_be_fixed: "باید درست شود",
        please_look: "نگاهش کنید",
        show_row: |row| format!("نمایش ردیف {} روی برچسب", number(&row)),
        smaller: |name, from, to| {
            format!(
                "{} کوچک شد تا جا شود: از {} به {} pt",
                isolated(name),
                number(&from),
                number(&to)
            )
        },
        overlaps: |name, other| {
            format!("{} و {} روی هم افتاده‌اند", isolated(name), isolated(other))
        },
        empty: |column| format!("{} خالی است", isolated(column)),
        the_object: |kind| name_in_sentence(kind).to_string(),
        printed_so_far: "چاپ‌شده‌ها",
        reports: "سیستم چاپ می‌گوید:",
        statuses: Statuses {
            idle: "آماده",
            printing: "در حال چاپ",
            stopped: "متوقف",
        },
        alerts: |word| match word {
            "media-empty" => Some("کاغذ ندارد"),
            "door-open" => Some("در چاپگر باز است"),
            "offline" => Some("خاموش یا قطع"),
            "connecting-to-device" => Some("در حال وصل شدن"),
            _ => None,
        },
        not_logged: "این چاپ در چاپ‌شده‌ها ثبت نشد:",
    },
    printer: Printer {
        title: |printer| format!("تنظیمات {}", isolated(printer)),
        darkness: "پررنگی",
        darkness_as_is: "پررنگی: همان تنظیم چاپگر",
        speed: "سرعت (اینچ در ثانیه)",
        speed_as_is: "سرعت: همان تنظیم چاپگر",
        shift_right: "جابه‌جایی به راست",
        shift_down: "جابه‌جایی به پایین",
        shift_hint: "راست و پایین یعنی وقتی لبه‌ای که اول از چاپگر بیرون می‌آید بالا باشد. عدد \
                     کمتر از ۰ به چپ یا بالا می‌برد.",
        cancel: "انصراف",
        save: "ذخیره",
    },
    printed: Printed {
        title: "چاپ‌شده‌ها",
        last: "۱۰۰ چاپ آخر، از جدید به قدیم.",
        nothing: "هنوز چیزی چاپ نشده است.",
        time: "زمان",
        printer: "چاپگر",
        label: "برچسب",
        labels: "تعداد",
        rows: "ردیف‌ها",
    },
};
