//! Turns free text (a caption, a pasted description, or a spoken transcript)
//! into ingredients + steps. Works for English, Arabic (incl. Lebanese dialect
//! wording) and French. Pure heuristics, no network, no model.

use once_cell::sync::Lazy;
use regex::Regex;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    pub ingredients: Vec<String>,
    pub steps: Vec<String>,
}

impl Parsed {
    /// Enough structure to call it a recipe.
    pub fn is_recipe(&self) -> bool {
        let ing = self.ingredients.iter().filter(|l| !l.starts_with("# ")).count();
        (ing >= 2 && !self.steps.is_empty()) || ing >= 4
    }

    pub fn score(&self) -> usize {
        let ing = self.ingredients.iter().filter(|l| !l.starts_with("# ")).count();
        ing * 2 + self.steps.len()
    }
}

// ---------------------------------------------------------------- vocabulary

const UNITS: &str = concat!(
    // English
    r"cups?|tbsps?|tbs|tablespoons?|tsps?|teaspoons?|grams?|gr|g|kgs?|kilograms?|kilos?|mls?|milliliters?|millilitres?|l|liters?|litres?|oz|ounces?|lbs?|pounds?|",
    r"pinch(?:es)?|cloves?|slices?|pieces?|cans?|tins?|bunch(?:es)?|handfuls?|sticks?|dash(?:es)?|sprigs?|packs?|packets?|bottles?|glass(?:es)?|",
    // French
    r"tasses?|cuill[eè]res?(?:\s+[àa]\s+(?:soupe|caf[eé]))?|c\.?\s*[àa]\s*[sc]\.?|pinc[eé]es?|gousses?|tranches?|verres?|bo[iî]tes?|sachets?|",
    // Arabic (diacritics are stripped before matching)
    r"كوب|كوبين|اكواب|أكواب|كاس|كأس|كاسة|كاسات|كاسين|ملعقة|ملعقتين|ملاعق|غرام|غ|جرام|كيلو|كيلوغرام|ملغ|لتر|حبة|حبات|حبتين|فص|فصوص|رشة|رشات|حفنة|علبة|علب|باكيت|شريحة|شرائح|قطعة|قطع|عود|اعواد|أعواد|ظرف|كيس"
);

const NUMBER_WORDS: &str = concat!(
    r"one|two|three|four|five|six|seven|eight|nine|ten|twelve|half|quarter|a|an|",
    r"un|une|deux|trois|quatre|cinq|six|sept|huit|neuf|dix|demi|",
    r"واحد|واحدة|اثنين|اتنين|ثلاث|ثلاثة|تلات|تلاتة|اربع|أربع|اربعة|أربعة|خمس|خمسة|ست|ستة|سبع|سبعة|ثمان|ثمانية|تسع|تسعة|عشر|عشرة|نص|نصف|ربع|ثلث"
);

const QTY: &str = r"(?:\d+(?:[.,]\d+)?(?:\s*/\s*\d+)?|[½¼¾⅓⅔⅛])(?:\s*[-–]\s*\d+(?:[.,]\d+)?)?";

static COOK_VERBS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:add|mix|stir|cook|bake|fry|boil|simmer|chop|slice|pour|heat|preheat|blend|whisk|knead|season|serve|drain|cover|bring|remove|combine|fold|grill|roast|saut[eé]|cut|put|place|let|leave|set|top|spread|wash|peel|grate|mash|marinate|rest|reduce|cool|sprinkle|garnish|transfer|dice|mince|fill|roll|wrap|toast|steam|whip|beat|squeeze|rinse|soak|flip|turn|taste|melt|stuff|shape|form|dip|coat|brush|layer|divide|refrigerate|freeze|bring|ajoutez|ajouter|m[eé]langez|m[eé]langer|faites|cuire|cuisez|versez|laissez|coupez|[eé]mincez|remuez|enfournez|pr[eé]chauffez|servez|hachez|[eé]plucher|[eé]pluchez|battez|incorporez|salez|poivrez|r[eé]servez|laver|lavez|d[eé]posez|mettez|montez|chauffez)\b",
        r"|(?:^|\s)(?:أضف|اضف|أضيف|اضيف|ضيف|ضيفي|ضيفوا|اخلط|اخلطي|اخلطوا|حرك|حركي|اقلي|اقلو|اسلق|اسلقي|اطبخ|اطبخي|قطع|قطعي|ضع|ضعي|حط|حطي|حطو|اترك|اتركي|سخن|سخني|شوي|اشوي|امزج|امزجي|اسكب|اسكبي|صب|صبي|اغلي|غطي|غط|قلب|قلبي|فرم|فرمي|اعجن|اعجني|ادخل|ادخلي|نزل|نزلي|خلي|خليه|خليها|قشر|قشري|اشطف|اغسل|اغسلي|قطّع|افرم|ارش|رش|رشي|زين|زيني|قدم|قدمي|اضافة|بعدين|بعدها|ثم)(?:\s|$)"
    ))
    .unwrap()
});

static ING_HEADER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"(?i)^(?:the |our |all |recipe )?(?:ingredients?|you(?:'| wi)?ll need|you need|what you(?:'| wi)?ll need|what you need|shopping list|ingr[eé]dients?|il vous faut|",
        r"المقادير|مقادير|المكونات|مكونات|اللي بدك|اللي بدنا|بدك|بدنا|الاغراض|الأغراض)\b"
    ))
    .unwrap()
});

static STEP_HEADER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"(?i)^(?:the |our |recipe )?(?:directions?|instructions?|methods?|steps?|preparation|procedure|how to make(?: it)?|to make|pr[eé]paration|[eé]tapes?|recette|",
        r"طريقة|الطريقة|التحضير|خطوات|الخطوات|طريقه|الطريقه)\b"
    ))
    .unwrap()
});

static STEP_MARKER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^\s*(?:(?:step|[eé]tape|خطوة|الخطوة)\s*\d+\s*[:.)\-]?\s*|\d{1,2}\s*[.)]\s+)").unwrap()
});

static QTY_UNIT: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(r"(?i)(?:^|[\s(\-–:])(?:{QTY})\s*(?:{UNITS})(?:[\s.,;:)]|$)")).unwrap()
});

static STARTS_QTY: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"^\s*(?:{QTY})(?:\s|$)")).unwrap());

static LEADING_NOISE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[^\p{L}\p{N}½¼¾⅓⅔⅛]+").unwrap());

// ------------------------------------------------------------- normalisation

pub fn normalize_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '٠'..='٩' => char::from_u32('0' as u32 + (c as u32 - '٠' as u32)).unwrap(),
            '۰'..='۹' => char::from_u32('0' as u32 + (c as u32 - '۰' as u32)).unwrap(),
            '٫' => '.',
            _ => c,
        })
        .collect()
}

/// Removes Arabic harakat and tatweel so keyword matching is simple.
pub fn strip_diacritics(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(*c as u32, 0x064B..=0x065F | 0x0670 | 0x0640))
        .collect()
}

fn normalize(text: &str) -> String {
    static KEYCAP: Lazy<Regex> = Lazy::new(|| Regex::new("([0-9])\u{FE0F}?\u{20E3}").unwrap());
    static INLINE_HDR: Lazy<Regex> = Lazy::new(|| {
        Regex::new(concat!(
            r"(?i)\s*\b(ingredients?|ingr[eé]dients?|directions?|instructions?|method|preparation|pr[eé]paration|steps)\s*[:：]\s*",
            r"|\s*(المقادير|المكونات|مكونات|طريقة التحضير|طريقة العمل|الطريقة|التحضير|اللي بدك|بدك|بدنا)\s*[:：]\s*"
        ))
        .unwrap()
    });
    let t = text.replace('\r', "");
    let t = strip_diacritics(&normalize_digits(&t));
    let t = KEYCAP.replace_all(&t, "$1. ");
    // Make "Ingredients: a, b, c" on one line into a header + body.
    let t = INLINE_HDR.replace_all(&t, |c: &regex::Captures| {
        let h = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str()).unwrap_or("");
        format!("\n{h}:\n")
    });
    t.into_owned()
}

fn clean_item(line: &str) -> String {
    let s = LEADING_NOISE.replace(line.trim(), "");
    let s = STEP_MARKER.replace(&s, "");
    s.trim().trim_end_matches(|c: char| c == ',' || c == ';' || c == '،').trim().to_string()
}

fn is_hashtag_line(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    if words.is_empty() {
        return false;
    }
    let tags = words.iter().filter(|w| w.starts_with('#') || w.starts_with('@')).count();
    tags * 2 >= words.len()
}

fn word_count(s: &str) -> usize {
    s.split_whitespace().count()
}

fn header_kind(line: &str) -> Option<Kind> {
    let t = LEADING_NOISE.replace(line.trim(), "").to_string();
    let t = t.trim_end_matches(|c: char| !c.is_alphanumeric()).to_string();
    if t.is_empty() || word_count(&t) > 6 || t.chars().count() > 40 {
        return None;
    }
    if COOK_VERBS.is_match(&t) && !ING_HEADER.is_match(&t) && !STEP_HEADER.is_match(&t) {
        return None;
    }
    if ING_HEADER.is_match(&t) {
        Some(Kind::Ing)
    } else if STEP_HEADER.is_match(&t) {
        Some(Kind::Steps)
    } else {
        None
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Ing,
    Steps,
}

fn looks_like_ingredient(line: &str) -> bool {
    let n = word_count(line);
    if n == 0 {
        return false;
    }
    if QTY_UNIT.is_match(line) {
        return true;
    }
    if STARTS_QTY.is_match(line) && n <= 10 {
        return true;
    }
    // short noun-ish line without sentence punctuation ("Salt", "Olive oil")
    n <= 4 && !line.ends_with('.') && !COOK_VERBS.is_match(line)
}

fn looks_like_step(raw: &str, cleaned: &str) -> bool {
    if STEP_MARKER.is_match(raw) {
        return true;
    }
    let n = word_count(cleaned);
    (n >= 5 && COOK_VERBS.is_match(cleaned)) || n >= 12
}

fn split_sentences(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        cur.push(c);
        if matches!(c, '.' | '!' | '?' | '؟' | '。') {
            let next = chars.get(i + 1).copied();
            if next.map_or(true, |n| n.is_whitespace()) {
                let t = cur.trim().to_string();
                if !t.is_empty() {
                    out.push(t);
                }
                cur.clear();
            }
        }
    }
    let t = cur.trim().to_string();
    if !t.is_empty() {
        out.push(t);
    }
    out
}

fn split_list_line(line: &str) -> Vec<String> {
    let parts: Vec<String> = line
        .split(|c| matches!(c, ',' | '،' | ';' | '•' | '|' | '·'))
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() >= 3 && parts.iter().all(|p| p.chars().count() <= 45) {
        parts
    } else {
        vec![line.to_string()]
    }
}

fn is_subheading(line: &str) -> bool {
    let t = line.trim();
    t.ends_with(':') && t.chars().count() <= 40 && !t.chars().any(|c| c.is_ascii_digit())
}

// ------------------------------------------------------------------- parsing

/// Parse a caption or pasted text that has line structure.
pub fn parse_text(text: &str) -> Parsed {
    let text = normalize(text);
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.trim().to_string())
        .collect();

    let has_header = lines.iter().any(|l| header_kind(l).is_some());
    let mut ing: Vec<String> = Vec::new();
    let mut steps: Vec<String> = Vec::new();

    if has_header {
        let mut mode: Option<Kind> = None;
        for raw in &lines {
            if raw.is_empty() || is_hashtag_line(raw) {
                continue;
            }
            if let Some(k) = header_kind(raw) {
                mode = Some(k);
                continue;
            }
            let item = clean_item(raw);
            if item.is_empty() {
                continue;
            }
            match mode {
                Some(Kind::Ing) => {
                    // Without an explicit steps header, the first step-like line ends the list.
                    if !looks_like_ingredient(&item) && looks_like_step(raw, &item) {
                        mode = Some(Kind::Steps);
                        push_step(&mut steps, raw, &item);
                    } else if is_subheading(&item) {
                        ing.push(format!("# {}", item.trim_end_matches(':')));
                    } else {
                        ing.extend(split_list_line(&item));
                    }
                }
                Some(Kind::Steps) => push_step(&mut steps, raw, &item),
                None => {}
            }
        }
    } else {
        for raw in &lines {
            if raw.is_empty() || is_hashtag_line(raw) {
                continue;
            }
            let item = clean_item(raw);
            if item.is_empty() {
                continue;
            }
            if looks_like_step(raw, &item) && !QTY_UNIT.is_match(&item) {
                push_step(&mut steps, raw, &item);
            } else if QTY_UNIT.is_match(&item) || (STARTS_QTY.is_match(&item) && word_count(&item) <= 8) {
                ing.push(item);
            }
        }
    }

    dedupe(&mut ing);
    Parsed { ingredients: ing, steps }
}

fn push_step(steps: &mut Vec<String>, _raw: &str, item: &str) {
    let sentences: Vec<String> = split_sentences(item).into_iter().filter(|s| word_count(s) >= 2).collect();
    if sentences.len() > 1 {
        steps.extend(sentences);
    } else {
        steps.push(item.to_string());
    }
}

/// Sentences of a block of text (used to show a raw transcript as steps).
pub fn sentences(text: &str) -> Vec<String> {
    split_sentences(&text.replace('\n', " ")).into_iter().filter(|s| word_count(s) >= 2).collect()
}

fn dedupe(v: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    v.retain(|x| seen.insert(x.to_lowercase()));
}

// ------------------------------------------------------------------- spoken

static SPOKEN_ING: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i)(?:^|[\s,;:(])((?:{QTY}|(?:{NUMBER_WORDS})(?:\s+(?:and|et|و)\s+(?:a\s+)?(?:half|demi|نص|نصف))?)\s*(?:{UNITS})(?:\s+(?:of|de|d'|من))?\s+[\p{{L}}'\-]+(?:\s+[\p{{L}}'\-]+){{0,2}})"
    ))
    .unwrap()
});

static DUAL_ING: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?:^|[\s,;:(])((?:كوبين|ملعقتين|كاسين|حبتين|كيلو)\s+[\p{L}]+(?:\s+[\p{L}]+){0,1})").unwrap()
});

static STOPWORDS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:and|then|with|into|in|to|until|for|until|et|puis|avec|dans|و|ثم|مع|في|على|بعدين|وبعدين|لحتى|حتى)$").unwrap()
});

fn trim_at_stopword(phrase: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for (i, w) in phrase.split_whitespace().enumerate() {
        if i >= 3 && STOPWORDS.is_match(w) {
            break;
        }
        if i >= 2 && STOPWORDS.is_match(w) {
            break;
        }
        out.push(w);
    }
    out.join(" ")
}

/// Parse a transcript of someone talking through a recipe.
pub fn parse_spoken(transcript: &str) -> Parsed {
    let text = strip_diacritics(&normalize_digits(transcript));
    let sentences = split_sentences(&text.replace('\n', " "));
    let mut ing: Vec<String> = Vec::new();
    let mut steps: Vec<String> = Vec::new();

    for s in &sentences {
        for cap in SPOKEN_ING.captures_iter(s) {
            if let Some(m) = cap.get(1) {
                let p = trim_at_stopword(m.as_str().trim());
                if word_count(&p) >= 2 {
                    ing.push(p);
                }
            }
        }
        for cap in DUAL_ING.captures_iter(s) {
            if let Some(m) = cap.get(1) {
                ing.push(trim_at_stopword(m.as_str().trim()));
            }
        }
        if COOK_VERBS.is_match(s) && word_count(s) >= 3 {
            steps.push(s.trim().to_string());
        }
    }

    // Spoken recipes with no punctuation come back as one long run of words.
    if steps.is_empty() && !ing.is_empty() {
        steps = sentences.iter().filter(|s| word_count(s) >= 3).cloned().collect();
    }
    dedupe(&mut ing);
    Parsed { ingredients: ing, steps }
}

// --------------------------------------------------------------------- title

pub fn clean_title(raw: &str) -> String {
    static SUFFIX: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\s*(?:[|•·\-–—]\s*)?(?:tiktok|youtube|instagram(?: photos and videos)?|facebook|watch)\s*$").unwrap()
    });
    static IG_PREFIX: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?is)^.*? on (?:instagram|facebook|tiktok):\s*").unwrap());
    static HASHTAG: Lazy<Regex> = Lazy::new(|| Regex::new(r"[#@]\S+").unwrap());
    let mut t = raw.trim().to_string();
    t = IG_PREFIX.replace(&t, "").to_string();
    t = t.trim_matches(|c| c == '"' || c == '“' || c == '”').to_string();
    for _ in 0..2 {
        t = SUFFIX.replace(&t, "").to_string();
    }
    t = HASHTAG.replace_all(&t, "").to_string();
    // Use only the first line / sentence.
    let first = t.lines().next().unwrap_or("").trim().to_string();
    let first = LEADING_NOISE.replace(&first, "").to_string();
    let mut first = first.split(|c| matches!(c, '.' | '!' | '|')).next().unwrap_or("").trim().to_string();
    if first.chars().count() > 70 {
        first = first.chars().take(67).collect::<String>().trim_end().to_string() + "…";
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_caption_with_headers() {
        let t = "Creamy garlic pasta 🍝\n\nIngredients:\n- 200g spaghetti\n- 3 cloves garlic\n- 1 cup cream\n- Salt\n\nMethod:\n1. Boil the pasta until al dente.\n2. Fry the garlic in butter for one minute.\n3. Add the cream and toss with the pasta.\n\n#pasta #foodtok";
        let p = parse_text(t);
        assert_eq!(p.ingredients, vec!["200g spaghetti", "3 cloves garlic", "1 cup cream", "Salt"]);
        assert_eq!(p.steps.len(), 3);
        assert!(p.steps[0].starts_with("Boil the pasta"));
        assert!(p.is_recipe());
    }

    #[test]
    fn inline_headers_and_comma_list() {
        let t = "Easy pancakes! Ingredients: 2 cups flour, 2 tbsp sugar, 1 tsp baking powder, 2 eggs, 1 cup milk. Directions: Mix the dry ingredients. Whisk in the eggs and milk. Cook on a hot pan until golden.";
        let p = parse_text(t);
        assert_eq!(p.ingredients.len(), 5, "{:?}", p.ingredients);
        assert!(p.ingredients[0].contains("flour"));
        assert!(p.steps.len() >= 3, "{:?}", p.steps);
    }

    #[test]
    fn arabic_caption_with_arabic_digits() {
        let t = "كبة مقلية 😍\n\nالمقادير:\n٢ كوب برغل ناعم\n٥٠٠ غرام لحمة مفرومة\nبصلة\nملح وبهارات\n\nطريقة التحضير:\n١. انقع البرغل بالماء لمدة عشر دقائق.\n٢. اخلط اللحمة مع البصل والبهارات.\n٣. شكل الكبة واقلها بالزيت الساخن.";
        let p = parse_text(t);
        assert_eq!(p.ingredients.len(), 4, "{:?}", p.ingredients);
        assert!(p.ingredients[0].starts_with("2 كوب"));
        assert_eq!(p.steps.len(), 3, "{:?}", p.steps);
        assert!(p.is_recipe());
    }

    #[test]
    fn lebanese_dialect_headers() {
        let t = "تبولة\nبدنا:\n٣ حزم بقدونس\n٤ حبات بندورة\n٢ ملعقة كبيرة برغل\nطريقة العمل:\nنفرم البقدونس ناعم ونحط عليه البندورة والبرغل ونضيف الليمون وزيت الزيتون.";
        let p = parse_text(t);
        assert!(p.ingredients.len() >= 2, "{:?}", p.ingredients);
        assert!(!p.steps.is_empty());
    }

    #[test]
    fn french_caption() {
        let t = "Crêpes faciles\nIngrédients :\n250 g de farine\n3 œufs\n50 cl de lait\n1 pincée de sel\nPréparation :\nMélangez la farine et les œufs. Ajoutez le lait petit à petit. Faites cuire dans une poêle chaude.";
        let p = parse_text(t);
        assert_eq!(p.ingredients.len(), 4, "{:?}", p.ingredients);
        assert!(p.steps.len() >= 2, "{:?}", p.steps);
    }

    #[test]
    fn no_headers_classified_per_line() {
        let t = "2 eggs\n1 cup sugar\n1/2 cup butter\nMix everything together in a large bowl.\nBake at 180C for 25 minutes until golden brown.";
        let p = parse_text(t);
        assert_eq!(p.ingredients.len(), 3, "{:?}", p.ingredients);
        assert_eq!(p.steps.len(), 2, "{:?}", p.steps);
    }

    #[test]
    fn plain_chatter_is_not_a_recipe() {
        let p = parse_text("Sunday vibes with the family ❤️ so grateful for these moments\n#family #sunday #blessed");
        assert!(!p.is_recipe());
    }

    #[test]
    fn keycap_numbering() {
        let t = "Ingredients\n2 eggs\n1 cup milk\n1 cup flour\nSteps\n1️⃣ Whisk the eggs and milk together\n2️⃣ Add the flour and stir until smooth";
        let p = parse_text(t);
        assert_eq!(p.steps.len(), 2, "{:?}", p.steps);
        assert!(p.steps[0].starts_with("Whisk"));
    }

    #[test]
    fn group_subheadings() {
        let t = "Ingredients:\nFor the dough:\n2 cups flour\n1 tsp salt\nFor the filling:\n200 g cheese\n1 egg\nMethod:\nMix the dough ingredients and knead for ten minutes.";
        let p = parse_text(t);
        assert!(p.ingredients.contains(&"# For the dough".to_string()), "{:?}", p.ingredients);
        assert!(p.ingredients.contains(&"# For the filling".to_string()));
        assert!(p.is_recipe());
    }

    #[test]
    fn spoken_english() {
        let t = "Hey guys today we are making hummus. Take two cups of chickpeas, one teaspoon of salt and half a cup of tahini. Add the chickpeas to the blender. Pour in the lemon juice and blend until smooth. Serve with olive oil on top.";
        let p = parse_spoken(t);
        assert!(p.ingredients.iter().any(|i| i.contains("chickpeas")), "{:?}", p.ingredients);
        assert!(p.ingredients.iter().any(|i| i.contains("salt")), "{:?}", p.ingredients);
        assert!(p.steps.len() >= 3, "{:?}", p.steps);
    }

    #[test]
    fn spoken_arabic() {
        let t = "اليوم رح نعمل حمص. حط كوبين حمص بالخلاط. ضيف ملعقة طحينة وعصير ليمون. اخلط الكل منيح لحتى يصير ناعم.";
        let p = parse_spoken(t);
        assert!(p.steps.len() >= 3, "{:?}", p.steps);
        assert!(!p.ingredients.is_empty(), "{:?}", p.ingredients);
    }

    #[test]
    fn titles() {
        assert_eq!(clean_title("Creamy garlic pasta 🍝 #pasta | TikTok"), "Creamy garlic pasta 🍝");
        assert_eq!(clean_title("chef on Instagram: \"Best brownies ever. Full recipe below\""), "Best brownies ever");
    }
}
