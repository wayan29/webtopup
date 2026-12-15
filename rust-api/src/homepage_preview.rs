#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    pub slug: String,
    pub icon: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operator {
    pub name: String,
    pub slug: String,
    pub icon: String,
    pub category_name: String,
    pub category_slug: String,
}

#[derive(Debug, Clone)]
pub struct PreviewSlider {
    pub name: String,
    pub link: String,
}

#[derive(Debug, Clone)]
pub struct OperatorsPage {
    pub brand: String,
    pub categories: Vec<Category>,
    pub operators: Vec<Operator>,
    pub selected_category: Option<String>,
    pub category_filter_invalid: bool,
}

pub fn render_operators(page: &OperatorsPage) -> String {
    let mut html = String::with_capacity(8192);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Operator</title><style>");
    html.push_str(STYLE);
    html.push_str(PRODUCT_STYLE);
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">");
    html.push_str(&escape_html(&page.brand));
    html.push_str("</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main><section class=\"hero\"><p class=\"eyebrow\">KATALOG DIGITAL</p><h1>Operator</h1><p>Operator pada kategori yang terlihat.</p><p class=\"notice\">Preview baca-saja; validasi dan pembelian tidak tersedia.</p></section><nav class=\"categories\" aria-label=\"Filter kategori operator\"><a class=\"category");
    if page.selected_category.is_none() && !page.category_filter_invalid {
        html.push_str(" selected\" aria-current=\"page");
    }
    html.push_str("\" href=\"/operators\">Semua</a>");
    for category in &page.categories {
        let selected = !page.category_filter_invalid
            && page.selected_category.as_deref() == Some(category.slug.as_str());
        let state = if selected {
            " selected\" aria-current=\"page"
        } else {
            ""
        };
        let href = format!("/operators?category={}", query_encode(&category.slug));
        let _ = write!(
            html,
            "<a class=\"category{state}\" href=\"{}\"><span aria-hidden=\"true\">{}</span> {}</a>",
            escape_html(&href),
            escape_html(&category.icon),
            escape_html(&category.name)
        );
    }
    html.push_str("</nav><section class=\"panel\">");
    if page.category_filter_invalid {
        html.push_str("<p class=\"empty\">Kategori tidak ditemukan.</p>");
    } else if page.operators.is_empty() {
        html.push_str("<p class=\"empty\">Belum ada operator pada kategori ini.</p>");
    }
    for operator in &page.operators {
        let slug = query_encode(&operator.slug);
        let category = escape_html(&operator.category_name);
        let name = escape_html(&operator.name);
        let icon = escape_html(if operator.icon.is_empty() {
            "🎮"
        } else {
            &operator.icon
        });
        let suffix = format!("?category={}", query_encode(&operator.category_slug));
        let _=write!(html,"<article class=\"product\"><span class=\"product-icon\" aria-hidden=\"true\">{icon}</span><div class=\"product-info\"><p class=\"product-category\">{category}</p><h2><a href=\"/operators/{slug}{suffix}\">{name}</a></h2></div></article>");
    }
    html.push_str("</section></main><footer>Operator publik untuk preview; validasi dan pembelian tidak tersedia.</footer></body></html>");
    html
}

#[derive(Debug, Clone)]
pub struct OperatorDetailPage {
    pub brand: String,
    pub name: String,
    pub category_name: String,
    pub icon: String,
    pub return_category: Option<String>,
}

pub fn render_operator_detail(page: &OperatorDetailPage) -> String {
    let mut html = String::with_capacity(4096);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>");
    html.push_str(&escape_html(&page.name));
    html.push_str("</title><style>");
    html.push_str(STYLE);
    html.push_str(".operator-detail{max-width:760px;margin:28px auto;padding:24px;border:1px solid var(--border);border-radius:14px;background:var(--panel)}.operator-detail-icon{font-size:2.5rem}");
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">");
    html.push_str(&escape_html(&page.brand));
    let search = query_encode(&page.name);
    let category_query = page.return_category.as_deref().map(query_encode);
    let (separator, category) = category_query
        .as_deref()
        .map_or(("", ""), |slug| ("?category=", slug));
    let _=write!(html,"</a><a class=\"category\" href=\"/products\">Katalog produk</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main><article class=\"operator-detail\"><span class=\"operator-detail-icon\" aria-hidden=\"true\">{}</span><p class=\"eyebrow\">Operator</p><h1>{}</h1><p>Kategori: {}</p><p class=\"notice\">Informasi baca-saja. Validasi akun dan pembelian tidak tersedia.</p><nav class=\"categories\" aria-label=\"Navigasi operator\"><a class=\"category\" href=\"/operators{separator}{category}\">Kembali ke direktori operator</a><a class=\"category\" href=\"/products?search={search}\">Lihat produk terkait</a></nav></article></main></body></html>",escape_html(&page.icon),escape_html(&page.name),escape_html(&page.category_name));
    html
}

#[derive(Debug, Clone)]
pub struct ArticleDetailPage {
    pub brand: String,
    pub title: String,
    pub category: String,
    pub excerpt: String,
    pub sanitized_content: String,
}

pub fn render_article_detail(page: &ArticleDetailPage) -> String {
    let mut html = String::with_capacity(8192);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>");
    html.push_str(&escape_html(&page.title));
    html.push_str("</title><style>");
    html.push_str(STYLE);
    html.push_str(".article{max-width:760px;margin:28px auto;padding:24px;border:1px solid var(--border);border-radius:14px;background:var(--panel)}.article-content{overflow-wrap:anywhere}.article-content a{color:var(--accent)}");
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">");
    html.push_str(&escape_html(&page.brand));
    html.push_str("</a><a class=\"category\" href=\"/articles\">Artikel</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main><article class=\"article\"><p class=\"eyebrow\">");
    html.push_str(&escape_html(&page.category));
    let _=write!(html,"</p><h1>{}</h1><p class=\"notice\">{}</p><section class=\"article-content\">{}</section><p>Preview baca-saja; komentar dan interaksi dinonaktifkan.</p><a class=\"category\" href=\"/articles\">Kembali ke artikel</a></article></main></body></html>",escape_html(&page.title),escape_html(&page.excerpt),page.sanitized_content);
    html
}

#[derive(Debug, Clone)]
pub struct PreviewArticle {
    pub title: String,
    pub excerpt: String,
    pub category: String,
    pub slug: String,
}

#[derive(Debug, Clone)]
pub struct PreviewReward {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub category: String,
    pub points_required: i64,
}

#[derive(Debug, Clone)]
pub struct RewardsPage {
    pub brand: String,
    pub rewards: Vec<PreviewReward>,
}

pub fn render_rewards(page: &RewardsPage) -> String {
    let mut html = String::with_capacity(8192);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Hadiah</title><style>");
    html.push_str(STYLE);
    html.push_str(PRODUCT_STYLE);
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">");
    html.push_str(&escape_html(&page.brand));
    html.push_str("</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main><section class=\"hero\"><p class=\"eyebrow\">REWARDS</p><h1>Hadiah</h1><p class=\"notice\">Preview baca-saja; penukaran hadiah tidak tersedia.</p></section><section class=\"panel\">");
    if page.rewards.is_empty() {
        html.push_str("<p class=\"empty\">Belum ada hadiah publik.</p>");
    }
    for reward in &page.rewards {
        let _=write!(html,"<article class=\"product\"><div class=\"product-info\"><p class=\"product-category\">{}</p><h2><a href=\"/rewards/{}\">{}</a></h2><p>{}</p><strong>{} poin</strong></div><span class=\"readonly\">Preview</span></article>",escape_html(&reward.category),reward.id,escape_html(&reward.name),escape_html(&reward.description),reward.points_required.max(0));
    }
    html.push_str("</section></main><footer>Hadiah publik saja. Penukaran tidak tersedia di preview.</footer></body></html>");
    html
}

pub struct RewardDetailPage {
    pub brand: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub points_required: i64,
}

pub fn render_reward_detail(page: &RewardDetailPage) -> String {
    let mut html = String::with_capacity(4096);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>");
    html.push_str(&escape_html(&page.name));
    html.push_str("</title><style>");
    html.push_str(STYLE);
    html.push_str(".reward{max-width:760px;margin:28px auto;padding:24px;border:1px solid var(--border);border-radius:14px;background:var(--panel)}.reward-points{color:var(--accent);font-weight:700}");
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">");
    html.push_str(&escape_html(&page.brand));
    let _=write!(html,"</a><a class=\"category\" href=\"/rewards\">Hadiah</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main><article class=\"reward\"><p class=\"eyebrow\">{}</p><h1>{}</h1><p>{}</p><p class=\"reward-points\">{} poin</p><p class=\"notice\">Penukaran hadiah tidak tersedia di preview.</p><a class=\"category\" href=\"/rewards\">Kembali ke hadiah</a></article></main></body></html>",escape_html(&page.category),escape_html(&page.name),escape_html(&page.description),page.points_required.max(0));
    html
}

#[derive(Debug, Clone)]
pub struct PreviewPaymentCategory {
    pub name: String,
    pub icon: String,
}

#[derive(Debug, Clone)]
pub struct PaymentCategoriesPage {
    pub brand: String,
    pub categories: Vec<PreviewPaymentCategory>,
}

pub fn render_payment_categories(page: &PaymentCategoriesPage) -> String {
    let mut html = String::with_capacity(4096);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Kategori Pembayaran</title><style>");
    html.push_str(STYLE);
    html.push_str(PRODUCT_STYLE);
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">");
    html.push_str(&escape_html(&page.brand));
    html.push_str("</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main><section class=\"hero\"><p class=\"eyebrow\">PEMBAYARAN</p><h1>Kategori Pembayaran</h1><p class=\"notice\">Metode dan instruksi pembayaran tidak ditampilkan.</p></section><section class=\"panel\">");
    if page.categories.is_empty() {
        html.push_str("<p class=\"empty\">Belum ada kategori pembayaran aktif.</p>");
    }
    for category in &page.categories {
        let icon = escape_html(&category.icon);
        let name = escape_html(&category.name);
        let _=write!(html,"<article class=\"product\"><span class=\"product-icon\" aria-hidden=\"true\">{icon}</span><div class=\"product-info\"><h2>{name}</h2></div></article>");
    }
    html.push_str("</section></main><footer>Kategori saja; detail pembayaran tidak tersedia di preview.</footer></body></html>");
    html
}

#[derive(Debug, Clone)]
pub struct PreviewFlashProduct {
    pub name: String,
    pub base_price: i64,
    pub offer_price: i64,
}

#[derive(Debug, Clone)]
pub struct PreviewFlashSale {
    pub name: String,
    pub products: Vec<PreviewFlashProduct>,
}

#[derive(Debug, Clone)]
pub struct FlashSalesPage {
    pub brand: String,
    pub sales: Vec<PreviewFlashSale>,
}

pub fn render_flash_sales(page: &FlashSalesPage) -> String {
    let mut html = String::with_capacity(8192);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Flash Sale</title><style>");
    html.push_str(STYLE);
    html.push_str(PRODUCT_STYLE);
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">");
    html.push_str(&escape_html(&page.brand));
    html.push_str("</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main data-test-flash-sales=\"true\"><section class=\"hero\"><p class=\"eyebrow\">PROMO</p><h1>Flash Sale</h1><p class=\"notice\">Preview baca-saja — transaksi dinonaktifkan.</p></section><section class=\"panel\">");
    if page.sales.is_empty() {
        html.push_str("<p class=\"empty\">Belum ada flash sale aktif.</p>");
    }
    for sale in &page.sales {
        let _ = write!(
            html,
            "<section class=\"flash-sale\"><h2>{}</h2>",
            escape_html(&sale.name)
        );
        if sale.products.is_empty() {
            html.push_str("<p>Tidak ada produk tersedia.</p>");
        }
        for product in &sale.products {
            let _=write!(html,"<article class=\"product\"><div class=\"product-info\"><h3>{}</h3><p><del>Rp{}</del> <strong class=\"product-price\">Rp{}</strong></p></div><span class=\"readonly\">Preview</span></article>",escape_html(&product.name),format_price(product.base_price),format_price(product.offer_price));
        }
        html.push_str("</section>");
    }
    html.push_str("</section></main><footer>Harga promo untuk preview. Pembelian tidak tersedia.</footer></body></html>");
    html
}

#[derive(Debug, Clone)]
pub struct ArticlesPage {
    pub brand: String,
    pub articles: Vec<PreviewArticle>,
}

pub fn render_articles(page: &ArticlesPage) -> String {
    let mut html = String::with_capacity(4096);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Artikel</title><style>");
    html.push_str(STYLE);
    html.push_str(PRODUCT_STYLE);
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">");
    html.push_str(&escape_html(&page.brand));
    html.push_str("</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main data-test-articles=\"true\"><section class=\"hero\"><p class=\"eyebrow\">INFORMASI</p><h1>Artikel</h1><p>Artikel yang dipublikasikan.</p><p class=\"notice\">Preview baca-saja.</p></section><section class=\"panel\">");
    if page.articles.is_empty() {
        html.push_str("<p class=\"empty\">Belum ada artikel yang dipublikasikan.</p>");
    }
    for article in &page.articles {
        let title = escape_html(&article.title);
        let excerpt = escape_html(&article.excerpt);
        let category = escape_html(&article.category);
        let slug = query_encode(&article.slug);
        let _=write!(html,"<article class=\"product\"><div class=\"product-info\"><p class=\"product-category\">{category}</p><h2><a href=\"/articles/{slug}\">{title}</a></h2><p>{excerpt}</p></div></article>");
    }
    html.push_str("</section></main><footer>Artikel publik untuk preview; gambar dan konten HTML tidak dimuat.</footer></body></html>");
    html
}

#[derive(Debug, Clone)]
pub struct HomePage {
    pub brand: String,
    pub title: String,
    pub description: String,
    pub categories: Vec<Category>,
    pub operators: Vec<Operator>,
    pub active_payment_methods: usize,
    pub active_sliders: usize,
    pub published_articles: usize,
    pub sliders: Vec<PreviewSlider>,
    pub selected_category: Option<String>,
    pub search: Option<String>,
    pub footer_text: String,
    pub terms_url: String,
    pub privacy_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogProduct {
    pub code: String,
    pub name: String,
    pub category_name: String,
    pub product_type_name: String,
    pub category_slug: String,
    pub operator_name: String,
    pub icon: String,
    pub product_type_slug: String,
    pub price_basic: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductsPage {
    pub brand: String,
    pub categories: Vec<Category>,
    pub products: Vec<CatalogProduct>,
    pub selected_category: Option<String>,
    pub search: Option<String>,
    pub page_number: i64,
    pub page_count: i64,
    pub total_products: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductTypeDetail {
    pub brand: String,
    pub name: String,
    pub category_name: String,
    pub operator_name: String,
    pub icon: String,
    pub open_time: String,
    pub close_time: String,
    pub open_24_hours: bool,
    pub estimated_delivery: String,
    pub process_type: String,
    pub sanitized_description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogProductType {
    pub name: String,
    pub slug: String,
    pub icon: String,
    pub category_name: String,
    pub category_slug: String,
    pub operator_name: String,
    pub operator_slug: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductTypesPage {
    pub brand: String,
    pub categories: Vec<Category>,
    pub operators: Vec<Operator>,
    pub types: Vec<CatalogProductType>,
    pub selected_category: Option<String>,
    pub selected_operator: Option<String>,
}

pub fn render_product_types(page: &ProductTypesPage) -> String {
    let mut html = String::with_capacity(8192);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Jenis Produk</title><style>");
    html.push_str(STYLE);
    html.push_str(PRODUCT_STYLE);
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">");
    html.push_str(&escape_html(&page.brand));
    html.push_str("</a><a class=\"category\" href=\"/products\">Katalog produk</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main data-test-product-types=\"true\"><section class=\"hero\"><p class=\"eyebrow\">KATALOG DIGITAL</p><h1>Jenis Produk</h1><p>Informasi jenis produk yang tersedia.</p><p class=\"notice\">Preview baca-saja — transaksi dinonaktifkan.</p></section><nav class=\"categories\" aria-label=\"Filter jenis produk\"><a class=\"category");
    if page.selected_category.is_none() && page.selected_operator.is_none() {
        html.push_str(" selected\" aria-current=\"true");
    }
    html.push_str("\" href=\"/product-types\">Semua</a>");
    for category in &page.categories {
        let selected = page.selected_category.as_deref() == Some(category.slug.as_str());
        let (class, current) = if selected {
            ("category selected", " aria-current=\"true\"")
        } else {
            ("category", "")
        };
        let href = product_type_filter_url(Some(&category.slug), page.selected_operator.as_deref());
        let _ = write!(
            html,
            "<a class=\"{class}\"{current} href=\"{}\"><span aria-hidden=\"true\">{}</span> {}</a>",
            escape_html(&href),
            escape_html(&category.icon),
            escape_html(&category.name)
        );
    }
    html.push_str(
        "</nav><nav class=\"categories\" aria-label=\"Filter operator\"><span>Operator:</span>",
    );
    for operator in &page.operators {
        let selected = page.selected_operator.as_deref() == Some(operator.slug.as_str());
        let (class, current) = if selected {
            ("category selected", " aria-current=\"true\"")
        } else {
            ("category", "")
        };
        let category = page
            .selected_category
            .as_deref()
            .unwrap_or(&operator.category_slug);
        let href = product_type_filter_url(Some(category), Some(&operator.slug));
        let _ = write!(
            html,
            "<a class=\"{class}\"{current} href=\"{}\">{}</a>",
            escape_html(&href),
            escape_html(&operator.name)
        );
    }
    html.push_str("</nav><section class=\"panel\">");
    if page.types.is_empty() {
        html.push_str("<p class=\"empty\">Belum ada jenis produk tersedia.</p>");
    }
    for kind in &page.types {
        let icon = escape_html(if kind.icon.is_empty() {
            "📦"
        } else {
            &kind.icon
        });
        let name = escape_html(&kind.name);
        let category = escape_html(&kind.category_name);
        let operator = escape_html(&kind.operator_name);
        let slug = query_encode(&kind.slug);
        let category_slug = query_encode(&kind.category_slug);
        let operator_slug = query_encode(&kind.operator_slug);
        let _=write!(html,"<article class=\"product\"><span class=\"product-icon\" aria-hidden=\"true\">{icon}</span><div class=\"product-info\"><p class=\"product-category\">{category} · {operator}</p><h2>{name}</h2><a class=\"category\" href=\"/products/types/{slug}?category={category_slug}&amp;operator={operator_slug}\">Detail info</a></div><span class=\"readonly\">Preview</span></article>");
    }
    html.push_str("</section></main><footer>Informasi katalog saja. Pembelian tidak tersedia.</footer></body></html>");
    html
}

fn product_type_filter_url(category: Option<&str>, operator: Option<&str>) -> String {
    let mut parts = Vec::new();
    if let Some(value) = category {
        parts.push(format!("category={}", query_encode(value)));
    }
    if let Some(value) = operator {
        parts.push(format!("operator={}", query_encode(value)));
    }
    if parts.is_empty() {
        "/product-types".into()
    } else {
        format!("/product-types?{}", parts.join("&"))
    }
}

pub fn render_product_type_detail(detail: &ProductTypeDetail) -> String {
    let mut html = String::with_capacity(4096);
    let brand = escape_html(&detail.brand);
    let name = escape_html(&detail.name);
    let category = escape_html(&detail.category_name);
    let operator = escape_html(&detail.operator_name);
    let icon = escape_html(&detail.icon);
    let hours = if detail.open_24_hours {
        "24 jam".to_owned()
    } else {
        format!(
            "{}–{}",
            escape_html(&detail.open_time),
            escape_html(&detail.close_time)
        )
    };
    let delivery = escape_html(if detail.estimated_delivery.trim().is_empty() {
        "Tidak tersedia"
    } else {
        &detail.estimated_delivery
    });
    let process = match detail.process_type.as_str() {
        "auto" => "Otomatis",
        "manual" => "Manual",
        _ => "Informasi proses tidak tersedia",
    };
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Detail Jenis Produk</title><style>");
    html.push_str(STYLE);
    html.push_str(".detail{max-width:760px;margin:28px auto;padding:0 16px}.detail-card{padding:24px;border:1px solid var(--border);border-radius:14px;background:var(--panel)}.detail-icon{font-size:2.5rem}.detail-grid{display:grid;grid-template-columns:minmax(130px,1fr) 2fr;gap:10px 18px}.detail-grid dt{color:var(--muted)}.detail-grid dd{margin:0;overflow-wrap:anywhere}.detail-description{margin-top:24px;border-top:1px solid var(--border);padding-top:18px}.detail-description img,.detail-description iframe,.detail-description video{display:none}@media(max-width:520px){.detail{margin:20px auto}.detail-card{padding:18px}.detail-grid{grid-template-columns:1fr}.detail-grid dd{margin-bottom:8px}}");
    let _=write!(html,"</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">{brand}</a><a class=\"category\" href=\"/products\">Katalog produk</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main class=\"detail\"><nav aria-label=\"Breadcrumb\"><a href=\"/products\">Katalog produk</a> / {category} / {operator}</nav><article class=\"detail-card\"><span class=\"detail-icon\" aria-hidden=\"true\">{icon}</span><h1>{name}</h1><dl class=\"detail-grid\"><dt>Kategori</dt><dd>{category}</dd><dt>Operator</dt><dd>{operator}</dd><dt>Jam operasional</dt><dd>{hours}</dd><dt>Estimasi pengiriman</dt><dd>{delivery}</dd><dt>Proses</dt><dd>{process}</dd></dl>");
    if !detail.sanitized_description.is_empty() {
        let _ = write!(
            html,
            "<section class=\"detail-description\" aria-label=\"Deskripsi\">{}</section>",
            detail.sanitized_description
        );
    }
    let _=write!(html,"<p class=\"notice\">Detail ini hanya informasi katalog uji. Pembelian tidak tersedia.</p><a class=\"category\" href=\"/products\">Kembali ke katalog</a></article></main><footer>Preview Rust — tidak ada transaksi yang dibuat.</footer></body></html>");
    html
}

#[cfg(test)]
mod product_type_detail_tests {
    use super::*;
    #[test]
    fn detail_displays_only_approved_read_only_fields() {
        let html = render_product_type_detail(&ProductTypeDetail {
            brand: "Test".into(),
            name: "Starter".into(),
            category_name: "Game".into(),
            operator_name: "Example".into(),
            icon: "🎮".into(),
            open_time: "09:00".into(),
            close_time: "17:00".into(),
            open_24_hours: false,
            estimated_delivery: "5 menit".into(),
            process_type: "auto".into(),
            sanitized_description: "<p>Detail publik.</p>".into(),
        });
        assert!(html.contains("<p>Detail publik.</p>"));
        assert!(html.contains("09:00–17:00"));
        assert!(html.contains("5 menit"));
        assert!(html.contains("Otomatis"));
        assert!(html.contains("Pembelian tidak tersedia"));
        for forbidden in [
            "costPrice",
            "vendor",
            "platinum",
            "validation",
            "instructionImage",
            "popupInfo",
            "Beli sekarang",
            "<script",
        ] {
            assert!(!html.contains(forbidden), "unexpected {forbidden}");
        }
    }
    #[test]
    fn detail_escapes_shell_fields_but_accepts_pre_sanitized_description() {
        let html = render_product_type_detail(&ProductTypeDetail {
            brand: "<b>".into(),
            name: "<script>alert(1)</script>".into(),
            category_name: "<img src=x>".into(),
            operator_name: "A & B".into(),
            icon: "\" onerror=alert(1)".into(),
            open_time: "<svg>".into(),
            close_time: "17:00".into(),
            open_24_hours: false,
            estimated_delivery: "".into(),
            process_type: "other".into(),
            sanitized_description: "<p>Deskripsi tersanitasi.</p>".into(),
        });
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("&lt;img src=x&gt;"));
        assert!(html.contains("Tidak tersedia"));
        assert!(html.contains("Informasi proses tidak tersedia"));
        assert!(html.contains("<p>Deskripsi tersanitasi.</p>"));
        assert!(!html.contains("<script>alert(1)</script>"));
    }
}

#[cfg(test)]
mod product_type_index_tests {
    use super::*;

    fn page() -> ProductTypesPage {
        ProductTypesPage {
            brand: "Danayasa".into(),
            categories: vec![Category {
                name: "Game".into(),
                slug: "game".into(),
                icon: "🎮".into(),
            }],
            operators: vec![Operator {
                name: "Operator".into(),
                slug: "operator".into(),
                icon: "🎮".into(),
                category_name: "Game".into(),
                category_slug: "game".into(),
            }],
            types: vec![CatalogProductType {
                name: "Voucher".into(),
                slug: "voucher".into(),
                icon: "🎟".into(),
                category_name: "Game".into(),
                category_slug: "game".into(),
                operator_name: "Operator".into(),
                operator_slug: "operator".into(),
            }],
            selected_category: None,
            selected_operator: None,
        }
    }

    #[test]
    fn renders_visible_type_links_and_honest_empty_state_without_actions() {
        let mut data = page();
        data.types[0].slug = "shared-type".into();
        data.types[0].category_slug = "game-a".into();
        data.types[0].operator_slug = "operator-a".into();
        data.types.push(CatalogProductType {
            name: "Second voucher".into(),
            slug: "shared-type".into(),
            icon: "🎟".into(),
            category_name: "Game B".into(),
            category_slug: "game-b".into(),
            operator_name: "Operator B".into(),
            operator_slug: "operator-b".into(),
        });
        let html = render_product_types(&data);
        assert!(html.contains(
            "href=\"/products/types/shared-type?category=game-a&amp;operator=operator-a\""
        ));
        assert!(html.contains(
            "href=\"/products/types/shared-type?category=game-b&amp;operator=operator-b\""
        ));
        assert!(html.contains("Voucher"));
        assert!(html.contains("Preview baca-saja"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("method=\"post\""));
        let mut empty = page();
        empty.types.clear();
        assert!(render_product_types(&empty).contains("Belum ada jenis produk tersedia."));
    }

    #[test]
    fn escapes_type_fields_and_preserves_selected_filters() {
        let mut data = page();
        data.types[0].name = "<script>alert(1)</script>".into();
        data.selected_category = Some("game".into());
        data.selected_operator = Some("operator".into());
        let html = render_product_types(&data);
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("category=game&amp;operator=operator"));
        assert!(!html.contains("<script>alert(1)</script>"));
    }
    #[test]
    fn marks_only_the_active_filter_for_each_navigation_group() {
        let data = page();
        let all = render_product_types(&data);
        assert!(all.contains("aria-current=\"true\" href=\"/product-types\">Semua</a>"));
        assert_eq!(all.matches("aria-current=\"true\"").count(), 1);
        let mut category = data.clone();
        category.selected_category = Some("game".into());
        let category_html = render_product_types(&category);
        assert!(
            category_html.contains("aria-current=\"true\" href=\"/product-types?category=game\"")
        );
        assert_eq!(category_html.matches("aria-current=\"true\"").count(), 1);
        category.selected_operator = Some("operator".into());
        let operator_html = render_product_types(&category);
        assert!(operator_html.contains(
            "aria-current=\"true\" href=\"/product-types?category=game&amp;operator=operator\""
        ));
        assert_eq!(operator_html.matches("aria-current=\"true\"").count(), 2);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionLookupResult {
    pub invoice_number: String,
    pub product_name: String,
    pub target: String,
    pub server_id: Option<String>,
    pub amount: i64,
    pub admin_fee: i64,
    pub unique_code: i64,
    pub total_amount: i64,
    pub payment_method_name: String,
    pub account_number: Option<String>,
    pub account_name: Option<String>,
    pub payment_status: String,
    pub transaction_status: String,
    pub expired_at: String,
    pub created_at: String,
    pub serial_number: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionLookupPage {
    pub invoice_input: String,
    pub error: Option<String>,
    pub result: Option<TransactionLookupResult>,
}

pub fn render_transaction_lookup(page: &TransactionLookupPage) -> String {
    let mut html = String::with_capacity(8192);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Cek Transaksi</title><style>");
    html.push_str(STYLE);
    html.push_str(TRANSACTION_STYLE);
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">Danayasa</a><a class=\"category\" href=\"/products\">Katalog produk</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main><section class=\"hero\"><p class=\"eyebrow\">BANTUAN PESANAN</p><h1>Cek Status Transaksi</h1><p>Masukkan nomor invoice dan nomor WhatsApp yang digunakan saat pemesanan.</p><p class=\"notice\">Lookup baca-saja. Detail pembayaran hanya ditampilkan jika kedua data cocok.</p></section><section class=\"panel\"><form class=\"search\" method=\"post\" action=\"/check-transaction\"><label for=\"invoice\">Nomor invoice</label><input id=\"invoice\" name=\"invoiceNumber\" type=\"text\" maxlength=\"128\" autocomplete=\"off\" required value=\"");
    html.push_str(&escape_html(&page.invoice_input));
    html.push_str("\"><label for=\"whatsapp\">Nomor WhatsApp</label><input id=\"whatsapp\" name=\"whatsapp\" type=\"tel\" maxlength=\"32\" autocomplete=\"tel\" required><button type=\"submit\">Cek transaksi</button></form>");
    if let Some(error) = page.error.as_deref() {
        let _ = write!(
            html,
            "<p class=\"lookup-error\" role=\"alert\">{}</p>",
            escape_html(error)
        );
    }
    if let Some(result) = page.result.as_ref() {
        render_lookup_result(&mut html, result);
    }
    html.push_str("</section></main><footer>Preview lokal — transaksi tidak dapat dibuat atau diubah.</footer></body></html>");
    html
}

fn render_lookup_result(html: &mut String, result: &TransactionLookupResult) {
    let invoice = escape_html(&result.invoice_number);
    let product = escape_html(&result.product_name);
    let target = escape_html(&result.target);
    let payment_method = escape_html(&result.payment_method_name);
    let payment_status = payment_status_label(&result.payment_status);
    let transaction_status = transaction_status_label(&result.transaction_status);
    let amount = format_price(result.amount);
    let admin_fee = format_price(result.admin_fee);
    let unique_code = format_price(result.unique_code);
    let total_amount = format_price(result.total_amount);
    let _ = write!(html, "<section class=\"lookup-result\" aria-labelledby=\"lookup-heading\"><h2 id=\"lookup-heading\">Detail invoice {invoice}</h2><p class=\"result-status\">Pembayaran: <strong>{payment_status}</strong> · Pesanan: <strong>{transaction_status}</strong></p><dl><dt>Produk</dt><dd>{product}</dd><dt>Nomor tujuan</dt><dd>{target}</dd>");
    if let Some(server_id) = result
        .server_id
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        let _ = write!(
            html,
            "<dt>ID server</dt><dd>{}</dd>",
            escape_html(server_id)
        );
    }
    let _ = write!(html, "<dt>Harga produk</dt><dd>Rp{amount}</dd><dt>Biaya admin</dt><dd>Rp{admin_fee}</dd><dt>Kode unik</dt><dd>Rp{unique_code}</dd><dt>Total transfer</dt><dd><strong>Rp{total_amount}</strong></dd><dt>Metode pembayaran</dt><dd>{payment_method}</dd>");
    if let Some(account_name) = result
        .account_name
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        let _ = write!(
            html,
            "<dt>Nama rekening</dt><dd>{}</dd>",
            escape_html(account_name)
        );
    }
    if let Some(account_number) = result
        .account_number
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        let _ = write!(
            html,
            "<dt>Nomor rekening</dt><dd>{}</dd>",
            escape_html(account_number)
        );
    }
    let _ = write!(
        html,
        "<dt>Kedaluwarsa</dt><dd>{}</dd><dt>Dibuat</dt><dd>{}</dd>",
        escape_html(&result.expired_at),
        escape_html(&result.created_at)
    );
    if let Some(serial_number) = result
        .serial_number
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        let _ = write!(
            html,
            "<dt>Nomor seri</dt><dd>{}</dd>",
            escape_html(serial_number)
        );
    }
    html.push_str("</dl></section>");
}

pub fn payment_status_label(value: &str) -> &'static str {
    match value {
        "waiting_payment" => "Menunggu pembayaran",
        "paid" => "Sudah dibayar",
        "expired" => "Kedaluwarsa",
        "cancelled" => "Dibatalkan",
        _ => "Tidak diketahui",
    }
}

pub fn transaction_status_label(value: &str) -> &'static str {
    match value {
        "pending" => "Menunggu proses",
        "processing" => "Sedang diproses",
        "success" => "Berhasil",
        "failed" => "Gagal",
        "cancelled" => "Dibatalkan",
        _ => "Tidak diketahui",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupInputError {
    Invoice,
    Whatsapp,
}

pub fn normalize_lookup_identity(
    invoice: &str,
    whatsapp: &str,
) -> Result<(String, String), LookupInputError> {
    let invoice = invoice.trim();
    if invoice.is_empty() || invoice.len() > 128 {
        return Err(LookupInputError::Invoice);
    }
    if whatsapp.len() > 32 {
        return Err(LookupInputError::Whatsapp);
    }
    let normalized_whatsapp = whatsapp
        .trim()
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>();
    if !(8..=20).contains(&normalized_whatsapp.len()) {
        return Err(LookupInputError::Whatsapp);
    }
    Ok((invoice.to_owned(), normalized_whatsapp))
}

#[cfg(test)]
mod lookup_input_tests {
    use super::*;

    #[test]
    fn normalizes_invoice_and_phone_like_the_existing_api() {
        assert_eq!(
            normalize_lookup_identity(" INV-1 ", "+62 (812) 3456-7890"),
            Ok(("INV-1".into(), "6281234567890".into()))
        );
        assert!(normalize_lookup_identity("   ", "081234567890").is_err());
        assert!(normalize_lookup_identity(&"I".repeat(129), "081234567890").is_err());
        assert!(normalize_lookup_identity("INV-1", "1234567").is_err());
        assert!(normalize_lookup_identity("INV-1", &"1".repeat(21)).is_err());
    }
}

#[cfg(test)]
mod transaction_lookup_tests {
    use super::*;

    fn result() -> TransactionLookupResult {
        TransactionLookupResult {
            invoice_number: "INV-123".into(),
            product_name: "Fixture <script>".into(),
            target: "081234567890".into(),
            server_id: Some("1234".into()),
            amount: 10_000,
            admin_fee: 500,
            unique_code: 123,
            total_amount: 10_623,
            payment_method_name: "Bank Test".into(),
            account_number: Some("123456".into()),
            account_name: Some("Nama Tujuan".into()),
            payment_status: "waiting_payment".into(),
            transaction_status: "pending".into(),
            expired_at: "2026-11-18T00:00:00Z".into(),
            created_at: "2026-11-17T00:00:00Z".into(),
            serial_number: None,
        }
    }

    #[test]
    fn renders_safe_lookup_form_and_gates_sensitive_result_fields() {
        let form = render_transaction_lookup(&TransactionLookupPage {
            invoice_input: "<script>".into(),
            error: None,
            result: None,
        });
        assert!(
            form.contains("<form class=\"search\" method=\"post\" action=\"/check-transaction\">")
        );
        assert!(form.contains("name=\"whatsapp\""));
        assert!(form.contains("&lt;script&gt;"));
        assert!(!form.contains("<script>"));
        assert!(!form.contains("name=\"password\""));
        assert!(!form.contains("<script"));

        let result = render_transaction_lookup(&TransactionLookupPage {
            invoice_input: String::new(),
            error: None,
            result: Some(result()),
        });
        assert!(result.contains("Rp10.623"));
        assert!(result.contains("Bank Test"));
        assert!(result.contains("123456"));
        assert!(result.contains("INV-123"));
        assert!(result.contains("&lt;script&gt;"));
        assert!(result.contains("<form class=\"search\" method=\"post\""));
    }

    #[test]
    fn hides_sensitive_fields_when_lookup_has_no_match() {
        let html = render_transaction_lookup(&TransactionLookupPage {
            invoice_input: "INV-NOT-FOUND".into(),
            error: Some("Transaksi tidak ditemukan".into()),
            result: None,
        });
        assert!(html.contains("Transaksi tidak ditemukan"));
        assert!(!html.contains("123456"));
        assert!(!html.contains("10.623"));
    }
}

#[cfg(test)]
mod product_tests {
    use super::*;

    fn page() -> ProductsPage {
        ProductsPage {
            brand: "Danayasa".into(),
            categories: vec![Category {
                name: "Game".into(),
                slug: "game".into(),
                icon: "🎮".into(),
            }],
            products: vec![CatalogProduct {
                code: "FIX-1K".into(),
                name: "Fixture 1K".into(),
                category_slug: "game".into(),
                category_name: "Game".into(),
                product_type_name: "Voucher".into(),
                operator_name: "Operator".into(),
                icon: "🎟".into(),
                product_type_slug: "voucher".into(),
                price_basic: 1000,
            }],
            selected_category: None,
            search: None,
            page_number: 1,
            page_count: 1,
            total_products: 1,
        }
    }

    #[test]
    fn renders_read_only_products_and_empty_state_without_javascript() {
        let mut data = page();
        data.products.clear();
        let html = render_products(&data);
        assert!(html.contains("<main"));
        assert!(html.contains("Belum ada produk tersedia."));
        assert!(html.contains("data-test-catalog"));
        assert!(!html.contains("<script"));

        let html = render_products(&page());
        let mut later = page();
        later.page_number = 2;
        later.page_count = 3;
        later.total_products = 3;
        let pagination = render_products(&later);
        assert!(pagination.contains("rel=\"prev\" aria-label=\"Halaman sebelumnya\""));
        assert!(pagination.contains("rel=\"next\" aria-label=\"Halaman berikutnya\""));
        assert!(pagination.contains("href=\"/products?page=1\""));
        assert!(pagination.contains("href=\"/products?page=3\""));
        let mut filtered = later;
        filtered.selected_category = Some("game & chill".into());
        filtered.search = Some("Fixture Product".into());
        let filtered_html = render_products(&filtered);
        assert!(filtered_html.contains("href=\"/products?category=game%20%26%20chill&amp;search=Fixture%20Product&amp;page=1\""));
        assert!(filtered_html.contains("href=\"/products?category=game%20%26%20chill&amp;search=Fixture%20Product&amp;page=3\""));
        let mut first = page();
        first.page_count = 3;
        first.total_products = 3;
        let first_html = render_products(&first);
        assert!(!first_html.contains("aria-label=\"Halaman sebelumnya\""));
        assert!(first_html.contains("href=\"/products?page=2\""));
        let mut last = first;
        last.page_number = 3;
        let last_html = render_products(&last);
        assert!(last_html.contains("href=\"/products?page=2\""));
        assert!(!last_html.contains("aria-label=\"Halaman berikutnya\""));
        let mut empty = page();
        empty.total_products = 0;
        assert!(!render_products(&empty).contains("aria-label=\"Halaman katalog\""));
        assert!(html.contains("aria-current=\"page\" href=\"/products\""));
        assert!(html.contains("Fixture 1K"));
        assert!(html.contains("Rp1.000"));
        assert!(html.contains("Preview baca-saja — transaksi dinonaktifkan."));
        assert!(!html.contains("Beli sekarang"));
        assert!(html.contains("href=\"/products/types/voucher\""));
        let mut legacy = page();
        legacy.products[0].product_type_slug.clear();
        assert!(!render_products(&legacy).contains("/products/types/"));
    }

    #[test]
    fn escapes_product_text_and_preserves_filter_navigation() {
        let mut data = page();
        data.products[0].name = "<script>alert(1)</script>".into();
        data.selected_category = Some("game".into());
        data.search = Some("<script>".into());
        let html = render_products(&data);
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("category=game"));
        assert!(html.contains("href=\"/products?search=%3Cscript%3E\">Semua</a>"));
        assert!(html.contains("href=\"/products?category=game&amp;search=%3Cscript%3E\""));
        assert!(html.contains("aria-current=\"page\" href=\"/products?category=game"));
        assert_eq!(html.matches("aria-current=").count(), 1);
        assert!(html.contains("value=\"&lt;script&gt;\""));
        assert!(!html.contains("<script>alert(1)</script>"));
    }
    #[test]
    fn catalog_product_links_operator_to_encoded_read_only_search() {
        let mut data = page();
        data.products[0].operator_name = "Operator A & B".into();
        let html = render_products(&data);
        assert!(html.contains("href=\"/products?search=Operator%20A%20%26%20B\""));
        assert!(!html.contains("method=\"post\""));
        assert!(!html.contains("Beli sekarang"));
    }

    #[test]
    fn operator_link_preserves_selected_category() {
        let mut data = page();
        data.selected_category = Some("game".into());
        let html = render_products(&data);
        assert!(html.contains("href=\"/products?category=game&amp;search=Operator\""));
    }
}

use std::fmt::Write;

fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

fn query_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte as char);
        } else {
            write!(encoded, "%{byte:02X}").expect("writing to String cannot fail");
        }
    }
    encoded
}

fn safe_preview_internal_link(raw: &str) -> Option<&str> {
    let value = raw.trim();
    let (without_fragment, fragment) = value
        .split_once('#')
        .map_or((value, None), |(a, b)| (a, Some(b)));
    let (path, query) = without_fragment
        .split_once('?')
        .map_or((without_fragment, None), |(a, b)| (a, Some(b)));
    if !path.starts_with('/')
        || path.starts_with("//")
        || path.contains('\\')
        || path
            .split('/')
            .any(|segment| segment == "." || segment == "..")
    {
        return None;
    }
    if path.chars().any(char::is_control)
        || query.is_some_and(|part| part.contains('\\') || part.chars().any(char::is_control))
        || fragment.is_some_and(|part| {
            part.contains('\\') || part.chars().any(char::is_control) || part.contains('/')
        })
    {
        return None;
    }
    for part in [Some(path), query, fragment].into_iter().flatten() {
        let bytes = part.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' {
                if i + 2 >= bytes.len()
                    || !bytes[i + 1].is_ascii_hexdigit()
                    || !bytes[i + 2].is_ascii_hexdigit()
                {
                    return None;
                }
                i += 3;
            } else {
                i += 1;
            }
        }
        let lower = part.to_ascii_lowercase();
        if ["%2f", "%5c", "%2e"]
            .iter()
            .any(|needle| lower.contains(needle))
        {
            return None;
        }
    }
    Some(value)
}

pub fn render_products(page: &ProductsPage) -> String {
    let mut html = String::with_capacity(8192);
    let brand = escape_html(&page.brand);
    html.push_str("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Katalog Produk</title><style>");
    html.push_str(STYLE);
    html.push_str(PRODUCT_STYLE);
    html.push_str("</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">");
    html.push_str(&brand);
    html.push_str("</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main data-test-catalog=\"true\"><section class=\"hero\"><p class=\"eyebrow\">KATALOG DIGITAL</p><h1>Katalog Produk</h1><p>Pilih kategori dan cari produk yang tersedia.</p><p class=\"notice\">Preview baca-saja — transaksi dinonaktifkan.</p></section><nav class=\"categories\" aria-label=\"Filter kategori\"><a class=\"category");
    if page.selected_category.is_none() {
        html.push_str(" selected\" aria-current=\"page");
    }
    let encoded_search = page.search.as_deref().map(query_encode);
    html.push_str("\" href=\"/products");
    if let Some(search) = &encoded_search {
        let _ = write!(html, "?search={search}");
    }
    html.push_str("\">Semua</a>");
    for category in &page.categories {
        let selected = page.selected_category.as_deref() == Some(category.slug.as_str());
        let class = if selected {
            "category selected"
        } else {
            "category"
        };
        let current = if selected {
            " aria-current=\"page\""
        } else {
            ""
        };
        let slug = query_encode(&category.slug);
        let name = escape_html(&category.name);
        let icon = escape_html(&category.icon);
        let _ = write!(
            html,
            "<a class=\"{class}\"{current} href=\"/products?category={slug}"
        );
        if let Some(search) = &encoded_search {
            let _ = write!(html, "&amp;search={search}");
        }
        let _ = write!(
            html,
            "\"><span aria-hidden=\"true\">{icon}</span> {name}</a>"
        );
    }
    let search = page.search.as_deref().unwrap_or_default();
    let escaped_search = escape_html(search);
    html.push_str("</nav><section class=\"panel\"><form class=\"search\" method=\"get\" action=\"/products\">");
    if let Some(category) = page.selected_category.as_deref() {
        let _ = write!(
            html,
            "<input type=\"hidden\" name=\"category\" value=\"{}\">",
            escape_html(category)
        );
    }
    let _ = write!(html, "<label for=\"product-search\">Cari produk, kode, atau operator</label><div class=\"search-row\"><input id=\"product-search\" name=\"search\" type=\"search\" maxlength=\"100\" value=\"{escaped_search}\" placeholder=\"Cari produk\"><button type=\"submit\">Cari</button></div></form>");

    let normalized_search = search.trim().to_lowercase();
    let mut shown = 0;
    for product in &page.products {
        if page
            .selected_category
            .as_ref()
            .is_some_and(|slug| slug != &product.category_slug)
        {
            continue;
        }
        if !normalized_search.is_empty()
            && !product.name.to_lowercase().contains(&normalized_search)
            && !product.code.to_lowercase().contains(&normalized_search)
            && !product
                .operator_name
                .to_lowercase()
                .contains(&normalized_search)
        {
            continue;
        }
        shown += 1;
        let name = escape_html(&product.name);
        let operator = escape_html(&product.operator_name);
        let product_type = escape_html(&product.product_type_name);
        let category = escape_html(&product.category_name);
        let icon = escape_html(if product.icon.is_empty() {
            "📦"
        } else {
            &product.icon
        });
        let price = format_price(product.price_basic);
        let operator_search = query_encode(&product.operator_name);
        let operator_filter = if let Some(category) = page.selected_category.as_deref() {
            format!(
                "category={}&search={operator_search}",
                query_encode(category)
            )
        } else {
            format!("search={operator_search}")
        };
        let _ = write!(html, "<article class=\"product\"><span class=\"product-icon\" aria-hidden=\"true\">{icon}</span><div class=\"product-info\"><p class=\"product-category\">{category} · <a href=\"/products?{}\">{operator}</a></p><h2>{name}</h2><p class=\"product-type\">{product_type}</p><strong class=\"product-price\">Rp{price}</strong>{}</div><span class=\"readonly\">Preview</span></article>", escape_html(&operator_filter), if product.product_type_slug.is_empty() { String::new() } else { format!("<a class=\"category\" href=\"/products/types/{}\">Detail info</a>", query_encode(&product.product_type_slug)) });
    }
    if shown == 0 {
        let message = if page.products.is_empty() {
            "Belum ada produk tersedia."
        } else {
            "Produk tidak ditemukan."
        };
        let _ = write!(html, "<p class=\"empty\">{message}</p>");
    }
    if page.total_products > 0 {
        let _ = write!(html, "<nav class=\"pagination\" aria-label=\"Halaman katalog\"><span>Menampilkan {} produk · Halaman {} dari {}</span>", page.total_products, page.page_number, page.page_count.max(1));
        if page.page_number > 1 {
            let _ = write!(
                html,
                "<a rel=\"prev\" aria-label=\"Halaman sebelumnya\" href=\"{}\">Sebelumnya</a>",
                escape_html(&page_url(&page, page.page_number - 1))
            );
        }
        if page.page_number < page.page_count {
            let _ = write!(
                html,
                "<a rel=\"next\" aria-label=\"Halaman berikutnya\" href=\"{}\">Berikutnya</a>",
                escape_html(&page_url(&page, page.page_number + 1))
            );
        }
        html.push_str("</nav>");
    }
    html.push_str("</section></main><footer>Produk dan harga hanya untuk preview. Pembelian tidak tersedia.</footer></body></html>");
    html
}

fn page_url(page: &ProductsPage, number: i64) -> String {
    let mut parts = Vec::new();
    if let Some(category) = page.selected_category.as_deref() {
        parts.push(format!("category={}", query_encode(category)));
    }
    if let Some(search) = page.search.as_deref() {
        parts.push(format!("search={}", query_encode(search)));
    }
    parts.push(format!("page={number}"));
    format!("/products?{}", parts.join("&"))
}
pub fn format_price(value: i64) -> String {
    let digits = value.max(0).to_string();
    let mut formatted = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index != 0 && (digits.len() - index) % 3 == 0 {
            formatted.push('.');
        }
        formatted.push(digit);
    }
    formatted
}
pub fn render_homepage(page: &HomePage) -> String {
    let mut html = String::with_capacity(8192);
    let brand = escape_html(&page.brand);
    let title = escape_html(&page.title);
    let description = escape_html(&page.description);
    let _ = write!(html, "<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta name=\"description\" content=\"{description}\"><title>{title}</title><style>{STYLE}{SLIDER_STYLE}{TRANSACTION_STYLE}</style></head><body><header class=\"topbar\"><a class=\"brand\" href=\"/\">{brand}</a><span class=\"preview-label\">Preview Rust — data uji</span></header><main data-test-catalog=\"true\"><section class=\"hero\"><p class=\"eyebrow\">KATALOG DIGITAL</p><h1>{title}</h1><p>{description}</p><p class=\"notice\">Pratinjau lokal menggunakan katalog uji. Bukan untuk transaksi.</p></section>");

    if page.categories.is_empty() {
        html.push_str("<section class=\"panel\"><h2>Kategori</h2><p>Belum ada kategori layanan.</p></section>");
    } else {
        html.push_str("<section class=\"panel\"><h2>Kategori</h2><nav class=\"categories\" aria-label=\"Kategori produk\">");
        let search_query = page.search.as_deref().map(query_encode);
        let all_state = if page.selected_category.is_none() {
            " selected\" aria-current=\"page"
        } else {
            ""
        };
        let _ = write!(html, "<a class=\"category{all_state}\" href=\"/");
        if let Some(search) = &search_query {
            let _ = write!(html, "?search={search}");
        }
        html.push_str("\">Semua</a>");
        for category in &page.categories {
            let slug = query_encode(&category.slug);
            let selected = page.selected_category.as_deref() == Some(category.slug.as_str());
            let class = if selected {
                "category selected"
            } else {
                "category"
            };
            let current = if selected {
                " aria-current=\"page\""
            } else {
                ""
            };
            let icon = escape_html(&category.icon);
            let name = escape_html(&category.name);
            let _ = write!(
                html,
                "<a class=\"{class}\"{current} href=\"/?category={slug}"
            );
            if let Some(search) = &search_query {
                let _ = write!(html, "&amp;search={search}");
            }
            let _ = write!(
                html,
                "\"><span aria-hidden=\"true\">{icon}</span> {name}</a>"
            );
        }
        html.push_str("</nav></section>");
    }
    html.push_str("<p><a class=\"category\" href=\"/products\">Lihat semua produk</a></p>");
    html.push_str(
        "<p><a class=\"category\" href=\"/check-transaction\">Cek status transaksi</a></p>",
    );
    html.push_str("<nav class=\"categories\" aria-label=\"Pratinjau baca-saja\"><a class=\"category\" href=\"/products\">Katalog produk</a><a class=\"category\" href=\"/product-types\">Jenis produk</a><a class=\"category\" href=\"/operators\">Direktori operator</a><a class=\"category\" href=\"/articles\">Artikel</a><a class=\"category\" href=\"/flash-sales\">Flash sale</a><a class=\"category\" href=\"/payment-categories\">Kategori pembayaran</a><a class=\"category\" href=\"/rewards\">Hadiah</a></nav>");
    let search = page.search.as_deref().unwrap_or_default();
    let escaped_search = escape_html(search);
    html.push_str("<section class=\"panel\"><h2>Operator</h2><form class=\"search\" method=\"get\" action=\"/\">");
    if let Some(category) = page.selected_category.as_deref() {
        let _ = write!(
            html,
            "<input type=\"hidden\" name=\"category\" value=\"{}\">",
            escape_html(category)
        );
    }
    let _ = write!(html, "<label for=\"search\">Cari operator</label><div class=\"search-row\"><input id=\"search\" name=\"search\" type=\"search\" value=\"{escaped_search}\" maxlength=\"100\" placeholder=\"Contoh: nama operator\"><button type=\"submit\">Cari</button></div></form>");
    let normalized_search = search.trim().to_lowercase();
    let mut visible_count = 0;
    for operator in &page.operators {
        if page
            .selected_category
            .as_ref()
            .is_some_and(|selected| selected != &operator.category_slug)
        {
            continue;
        }
        if !normalized_search.is_empty()
            && !operator.name.to_lowercase().contains(&normalized_search)
        {
            continue;
        }
        visible_count += 1;
        let name = escape_html(&operator.name);
        let icon = escape_html(if operator.icon.is_empty() {
            "🎮"
        } else {
            &operator.icon
        });
        let category = escape_html(&operator.category_name);
        let operator_slug = query_encode(&operator.slug);
        let category_slug = query_encode(&operator.category_slug);
        let _ = write!(html, "<article class=\"operator\"><span class=\"operator-icon\" aria-hidden=\"true\">{icon}</span><span><strong><a href=\"/operators/{operator_slug}?category={category_slug}\">{name}</a></strong><small>{category}</small></span></article>");
    }
    if visible_count == 0 {
        let empty_message = if page.operators.is_empty() {
            "Belum ada operator pada kategori ini."
        } else {
            "Operator tidak ditemukan."
        };
        let _ = write!(html, "<p class=\"empty\">{empty_message}</p>");
    }
    html.push_str("</section><section class=\"summary\" aria-label=\"Informasi layanan\">");
    let payments = if page.active_payment_methods == 0 {
        "Belum ada metode pembayaran aktif.".to_string()
    } else {
        format!(
            "{} metode pembayaran aktif dikonfigurasi.",
            page.active_payment_methods
        )
    };
    let articles = if page.published_articles == 0 {
        "Tidak ada artikel yang dipublikasikan.".to_string()
    } else {
        format!("{} artikel dipublikasikan.", page.published_articles)
    };
    let _ = write!(html, "<article class=\"panel\"><h2>Pembayaran</h2><p>{}</p></article><article class=\"panel\"><h2>Banner</h2>", escape_html(&payments));
    if page.sliders.is_empty() {
        html.push_str("<p>Belum ada banner aktif.</p>");
    } else {
        html.push_str("<ul class=\"slider-list\">");
        for slider in &page.sliders {
            let name = escape_html(&slider.name);
            if let Some(link) = safe_preview_internal_link(&slider.link) {
                let _ = write!(
                    html,
                    "<li><a href=\"{}\">{name}</a></li>",
                    escape_html(link)
                );
            } else {
                let _ = write!(html, "<li>{name}</li>");
            }
        }
        html.push_str("</ul>");
    }
    let _=write!(html,"</article><article class=\"panel\"><h2>Artikel</h2><p>{}</p></article></section></main><footer>{}",escape_html(&articles),escape_html(if page.footer_text.trim().is_empty(){"Preview lokal — katalog berisi data uji."}else{&page.footer_text}));
    for (label, url) in [
        ("Syarat dan ketentuan", page.terms_url.as_str()),
        ("Kebijakan privasi", page.privacy_url.as_str()),
    ] {
        if let Some(safe_url) = safe_preview_internal_link(url) {
            let _ = write!(
                html,
                " · <a href=\"{}\">{}</a>",
                escape_html(safe_url),
                label
            );
        } else if !url.trim().is_empty() {
            let _ = write!(html, " · {}: {}", label, escape_html(url));
        }
    }
    html.push_str("</footer></body></html>");
    html
}

const STYLE: &str = r#"
:root{color-scheme:dark;--bg:#10111a;--panel:#1c1e2c;--border:#34374d;--text:#f4f4f5;--muted:#a3a8bd;--accent:#fb923c;--warning:#fbbf24}*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--text);font:16px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif}.topbar{height:64px;display:flex;align-items:center;justify-content:space-between;padding:0 max(20px,calc((100vw - 1100px)/2));border-bottom:1px solid var(--border);background:#151621}.brand{color:var(--text);font-weight:750;text-decoration:none;font-size:1.1rem}.preview-label,.eyebrow{color:var(--accent);font-size:.75rem;font-weight:700;letter-spacing:.08em}.preview-label{border:1px solid #854d0e;border-radius:999px;padding:4px 10px}main{max-width:1100px;margin:auto;padding:36px 20px 56px}.hero{padding:28px 0 32px}.hero h1{font-size:clamp(2rem,5vw,3.5rem);line-height:1.1;margin:10px 0}.hero>p:not(.eyebrow){color:var(--muted)}.notice{display:inline-block;background:#332617;color:#fde68a!important;border:1px solid #854d0e;padding:8px 12px;border-radius:8px;font-size:.9rem}.panel{background:var(--panel);border:1px solid var(--border);border-radius:12px;padding:20px;margin:0 0 18px}.panel h2{margin:0 0 14px;font-size:1.05rem}.panel p,.empty{color:var(--muted)}.categories{display:flex;flex-wrap:wrap;gap:8px}.category{display:inline-flex;gap:8px;align-items:center;color:var(--text);text-decoration:none;border:1px solid var(--border);border-radius:8px;padding:8px 12px}.category:hover,.category.selected{border-color:var(--accent);color:#fed7aa}.search{display:grid;gap:8px;margin-bottom:16px}.search label{font-size:.9rem;color:var(--muted)}.search-row{display:flex;gap:8px}.search input{min-width:0;flex:1;padding:10px 12px;background:#11121c;color:var(--text);border:1px solid var(--border);border-radius:8px;font:inherit}.search input:focus{outline:2px solid var(--accent);outline-offset:1px}.search button{padding:9px 16px;border:0;border-radius:8px;background:var(--accent);color:#27160b;font:inherit;font-weight:700}.operator{display:flex;align-items:center;gap:12px;border-top:1px solid var(--border);padding:14px 0}.operator-icon{width:42px;height:42px;display:grid;place-items:center;background:#282a3b;border-radius:9px;font-size:1.3rem}.operator strong,.operator small{display:block}.operator small{color:var(--muted);margin-top:2px}.summary{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:14px}.summary .panel{margin:0}footer{border-top:1px solid var(--border);padding:20px;text-align:center;color:var(--muted);font-size:.85rem}@media(max-width:640px){.topbar{padding:0 16px}.preview-label{font-size:.65rem}main{padding:20px 14px 36px}.hero{padding:20px 0 24px}.panel{padding:16px}.summary{grid-template-columns:1fr}}
"#;

const PRODUCT_STYLE: &str = r#".product{display:flex;align-items:center;gap:14px;padding:16px 0;border-top:1px solid var(--border)}.product-icon{width:48px;height:48px;display:grid;place-items:center;flex:none;border-radius:10px;background:#282a3b;font-size:1.4rem}.product-info{min-width:0;flex:1}.product-info h2{margin:2px 0;font-size:1rem}.product-category,.product-type{margin:0;color:var(--muted);font-size:.85rem}.product-price{display:block;margin-top:6px;color:#fdba74;font-size:1.05rem}.readonly{flex:none;border:1px solid var(--border);border-radius:999px;padding:4px 10px;color:var(--muted);font-size:.75rem}.pagination{display:flex;align-items:center;justify-content:space-between;gap:12px;margin-top:18px;color:var(--muted);font-size:.85rem}.pagination a{color:var(--text);border:1px solid var(--border);border-radius:8px;padding:7px 10px;text-decoration:none}.pagination a:hover{border-color:var(--accent);color:#fed7aa}.panel{min-width:0}.search-row{display:flex;gap:8px;min-width:0}.search-row input{min-width:0;flex:1}.search-row button{flex:none}@media(max-width:500px){.product{align-items:flex-start;gap:10px}.product-icon{width:40px;height:40px}.readonly{font-size:.7rem}.pagination{flex-wrap:wrap}.pagination span{flex-basis:100%}}"#;

const TRANSACTION_STYLE: &str = r#".search{display:grid;gap:8px}.search label{font-size:.9rem;color:var(--muted);margin-top:8px}.search input{width:100%;padding:10px 12px;background:#11121c;color:var(--text);border:1px solid var(--border);border-radius:8px;font:inherit}.search input:focus{outline:2px solid var(--accent);outline-offset:1px}.search button{justify-self:start;padding:9px 16px;border:0;border-radius:8px;background:var(--accent);color:#27160b;font:inherit;font-weight:700;margin-top:8px}.lookup-error{padding:10px;border:1px solid #7f1d1d;border-radius:8px;background:#3a171c;color:#fecaca}.lookup-result{border-top:1px solid var(--border);margin-top:20px;padding-top:18px}.lookup-result h2{font-size:1.1rem}.result-status{color:var(--muted)}.lookup-result dl{display:grid;grid-template-columns:minmax(120px,1fr) 2fr;gap:8px 16px}.lookup-result dt{color:var(--muted)}.lookup-result dd{margin:0;overflow-wrap:anywhere}.lookup-result dd strong{color:#fdba74}@media(max-width:520px){.lookup-result dl{grid-template-columns:1fr}.lookup-result dd{margin-bottom:10px}.topbar{height:auto;min-height:64px;display:grid;grid-template-columns:minmax(0,1fr) auto;gap:8px;padding:8px 14px}.topbar .brand{grid-column:1;grid-row:1}.topbar .category{grid-column:1;grid-row:2;width:max-content;white-space:nowrap;padding:6px 9px;font-size:.8rem}.topbar .preview-label{grid-column:2;grid-row:1;justify-self:end;white-space:nowrap;font-size:.62rem;letter-spacing:.02em}}.search-row{min-width:0}.search-row button{flex:none}"#;
const SLIDER_STYLE: &str = r#".slider-list{display:grid;gap:8px;padding-left:20px}.slider-list li{overflow-wrap:anywhere}.slider-list a{color:var(--text);text-decoration:underline;text-underline-offset:3px}.slider-list a:focus-visible{outline:2px solid var(--accent);outline-offset:3px}"#;
mod tests {
    use super::*;

    fn empty_page() -> HomePage {
        HomePage {
            brand: "Danayasa".into(),
            title: "Beranda".into(),
            description: "Katalog layanan".into(),
            categories: Vec::new(),
            operators: Vec::new(),
            active_payment_methods: 0,
            active_sliders: 0,
            sliders: Vec::new(),
            published_articles: 0,
            selected_category: None,
            search: None,
            footer_text: String::new(),
            terms_url: String::new(),
            privacy_url: String::new(),
        }
    }

    #[test]
    fn renders_semantic_homepage_and_honest_empty_states() {
        let html = render_homepage(&empty_page());

        assert!(html.contains("<main"));
        assert!(html.contains("<h1"));
        assert!(html.contains("Belum ada kategori layanan"));
        assert!(html.contains("Belum ada metode pembayaran aktif"));
        assert!(html.contains("Belum ada banner aktif"));
        assert!(html.contains("Tidak ada artikel yang dipublikasikan"));
        assert!(html.contains("</section><section class=\"summary\" aria-label=\"Informasi layanan\"><article class=\"panel\"><h2>Pembayaran</h2>"));
        assert!(html.contains("href=\"/products\">Lihat semua produk</a>"));
        assert!(html.contains("href=\"/check-transaction\">Cek status transaksi</a>"));
        assert!(html.contains("data-test-catalog"));
        assert!(!html.contains("<script"));
    }

    #[test]
    fn homepage_operator_cards_link_to_encoded_detail_slug() {
        let mut page = empty_page();
        page.operators.push(Operator {
            name: "Operator".into(),
            slug: "operator-a".into(),
            icon: "🎮".into(),
            category_name: "Game".into(),
            category_slug: "game".into(),
        });
        let html = render_homepage(&page);
        assert!(html.contains("href=\"/operators/operator-a?category=game\""));
    }

    #[test]
    fn homepage_links_to_each_read_only_preview_surface() {
        let html = render_homepage(&empty_page());
        for route in [
            "/products",
            "/product-types",
            "/operators",
            "/articles",
            "/flash-sales",
            "/payment-categories",
            "/rewards",
        ] {
            assert!(
                html.contains(&format!("href=\"{route}\"")),
                "missing preview route {route}"
            );
        }
        assert!(!html.contains("method=\"post\""));
    }

    #[test]
    fn escapes_untrusted_catalog_and_settings_text() {
        let mut page = empty_page();
        page.brand = "<script>alert(1)</script>".into();
        page.title = "A & B".into();
        page.categories.push(Category {
            name: "<img src=x onerror=alert(1)>".into(),
            slug: "test".into(),
            icon: "\" onerror=alert(1)".into(),
        });
        page.operators.push(Operator {
            name: "Operator <test>".into(),

            slug: "operator".into(),
            icon: "🎮".into(),
            category_name: "Kategori".into(),
            category_slug: "test".into(),
        });

        let html = render_homepage(&page);

        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("A &amp; B"));
        assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;"));
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(!html.contains("<img src=x onerror=alert(1)>"));
    }

    #[test]
    fn renders_slider_names_without_loading_images_or_linking_external_hosts() {
        let mut page = empty_page();
        page.sliders = vec![
            PreviewSlider {
                name: "Local promo".into(),
                link: "/promo?x=1&y=2".into(),
            },
            PreviewSlider {
                name: "External promo".into(),
                link: "https://example.invalid/promo".into(),
            },
            PreviewSlider {
                name: "Protocol relative".into(),
                link: "//example.invalid/promo".into(),
            },
        ];
        let html = render_homepage(&page);
        assert!(html.contains("href=\"/promo?x=1&amp;y=2\""));
        assert!(html.contains("Local promo"));
        assert!(html.contains("External promo"));
        assert!(!html.contains("<img"));
        assert!(!html.contains("images.invalid"));
        assert!(!html.contains("href=\"https://example.invalid"));
        assert!(!html.contains("href=\"//example.invalid"));
    }
    #[test]
    fn homepage_displays_untrusted_slider_links_as_text() {
        let mut page = empty_page();
        page.sliders = vec![
            PreviewSlider {
                name: "Backslash link".into(),
                link: "/\\\\evil.example".into(),
            },
            PreviewSlider {
                name: "Protocol-relative link".into(),
                link: "//evil.example".into(),
            },
            PreviewSlider {
                name: "Control-character link".into(),
                link: "/promo\nhttps://evil.example".into(),
            },
            PreviewSlider {
                name: "Dot-segment link".into(),
                link: "/../account".into(),
            },
        ];
        let html = render_homepage(&page);
        assert!(!html.contains("href=\"/\\\\evil.example\""));
        assert!(!html.contains("href=\"//evil.example\""));
        assert!(!html.contains("href=\"/promo"));
        assert!(!html.contains("href=\"/../account\""));
        assert!(html.contains("Backslash link"));
    }

    #[test]
    fn homepage_renders_escaped_public_footer_and_safe_policy_links() {
        let mut page = empty_page();
        page.footer_text = "Copyright <Danayasa>".into();
        page.terms_url = "/terms".into();
        page.privacy_url = "https://external.example/privacy".into();
        let html = render_homepage(&page);
        assert!(html.contains("Copyright &lt;Danayasa&gt;"));
        assert!(html.contains("href=\"/terms\""));
        assert!(html.contains("https://external.example/privacy"));
        assert!(!html.contains("href=\"https://external.example/privacy\""));
        page.terms_url = "//evil.example/terms".into();
        assert!(!render_homepage(&page).contains("href=\"//evil.example/terms\""));
    }

    #[test]
    fn homepage_search_row_has_shrinkable_mobile_layout() {
        let html = render_homepage(&empty_page());
        assert!(html.contains(".search-row{min-width:0}"));
        assert!(html.contains(".search-row button{flex:none}"));
    }

    #[cfg(test)]
    mod article_index_tests {
        use super::*;

        #[test]
        fn renders_text_only_published_article_cards_and_empty_state() {
            let page = ArticlesPage {
                brand: "Danayasa".into(),
                articles: vec![PreviewArticle {
                    title: "Update".into(),
                    excerpt: "Ringkasan <aman>".into(),
                    category: "Berita".into(),
                    slug: "update".into(),
                }],
            };
            let html = render_articles(&page);
            assert!(html.contains("Update"));
            assert!(html.contains("Ringkasan &lt;aman&gt;"));
            assert!(html.contains("Berita"));
            assert!(!html.contains("<img"));
            assert!(!html.contains("<script"));
            let empty = render_articles(&ArticlesPage {
                brand: "Danayasa".into(),
                articles: Vec::new(),
            });
            assert!(empty.contains("Belum ada artikel yang dipublikasikan."));
        }
    }

    #[cfg(test)]
    mod article_detail_tests {
        use super::*;

        #[test]
        fn renders_escaped_article_metadata_and_sanitized_text_without_images() {
            let page=ArticleDetailPage{brand:"Danayasa".into(),title:"<script>Title</script>".into(),category:"News & Updates".into(),excerpt:"Short <summary>".into(),sanitized_content:"<p>Safe <strong>text</strong></p><a href=\"https://example.test\" rel=\"noopener noreferrer\">link</a>".into()};
            let html = render_article_detail(&page);
            assert!(html.contains("&lt;script&gt;Title&lt;/script&gt;"));
            assert!(html.contains("Short &lt;summary&gt;"));
            assert!(html.contains("<p>Safe <strong>text</strong></p>"));
            assert!(html.contains("rel=\"noopener noreferrer\""));
            assert!(!html.contains("<img"));
            assert!(!html.contains("<script>Title</script>"));
            assert!(!html.contains("method=\"post\""));
            let index = render_articles(&ArticlesPage {
                brand: "Danayasa".into(),
                articles: vec![PreviewArticle {
                    title: "Article".into(),
                    excerpt: "Excerpt".into(),
                    category: "News".into(),
                    slug: "story".into(),
                }],
            });
            assert!(index.contains("href=\"/articles/story\""));
        }

        #[test]
        fn article_detail_rendering_receives_only_allowlisted_html() {
            let sanitized=crate::services::product_description::sanitize_product_description("<p>Safe</p><img src='https://image.invalid/a' onerror='x'><script>alert(1)</script><a href='javascript:alert(1)'>bad</a>");
            assert_eq!(
                sanitized,
                "<p>Safe</p><a rel=\"noopener noreferrer\">bad</a>"
            );
            let page = ArticleDetailPage {
                brand: "B".into(),
                title: "T".into(),
                category: "C".into(),
                excerpt: "E".into(),
                sanitized_content: sanitized,
            };
            let html = render_article_detail(&page);
            assert!(!html.contains("<img"));
            assert!(!html.contains("<script"));
            assert!(!html.contains("javascript:"));
            assert!(!html.contains("image.invalid"));
        }
    }

    #[cfg(test)]
    mod flash_sale_tests {
        use super::*;

        #[test]
        fn renders_public_offer_prices_without_stock_or_images() {
            let page = FlashSalesPage {
                brand: "Danayasa".into(),
                sales: vec![PreviewFlashSale {
                    name: "Promo".into(),
                    products: vec![PreviewFlashProduct {
                        name: "Voucher".into(),
                        base_price: 10000,
                        offer_price: 7500,
                    }],
                }],
            };
            let html = render_flash_sales(&page);
            assert!(html.contains("Promo"));
            assert!(html.contains("Voucher"));
            assert!(html.contains("Rp10.000"));
            assert!(html.contains("Rp7.500"));
            assert!(!html.contains("stock"));
            assert!(!html.contains("soldCount"));
            assert!(!html.contains("<img"));
            assert!(!html.contains("Beli sekarang"));
            assert!(render_flash_sales(&FlashSalesPage {
                brand: "Danayasa".into(),
                sales: Vec::new()
            })
            .contains("Belum ada flash sale aktif."));
        }
    }

    #[cfg(test)]
    mod reward_detail_tests {
        use super::*;

        #[test]
        fn renders_escaped_reward_detail_without_stock_or_redemption() {
            let html = render_reward_detail(&RewardDetailPage {
                brand: "Danayasa".into(),
                name: "Gift <A>".into(),
                description: "Public <reward>".into(),
                category: "Merch".into(),
                points_required: 250,
            });
            assert!(html.contains("Gift &lt;A&gt;"));
            assert!(html.contains("Public &lt;reward&gt;"));
            assert!(html.contains("250 poin"));
            assert!(!html.contains("stock"));
            assert!(!html.contains("Tukar"));
            assert!(!html.contains("<img"));
            assert!(!html.contains("<script"));
        }
    }

    #[cfg(test)]
    mod payment_category_tests {
        use super::*;

        #[test]
        fn renders_active_payment_category_names_without_method_details() {
            let page = PaymentCategoriesPage {
                brand: "Danayasa".into(),
                categories: vec![PreviewPaymentCategory {
                    name: "Bank <A>".into(),
                    icon: "🏦".into(),
                }],
            };
            let html = render_payment_categories(&page);
            assert!(html.contains("Bank &lt;A&gt;"));
            assert!(html.contains("🏦"));
            assert!(!html.contains("accountNumber"));
            assert!(!html.contains("<img"));
            assert!(!html.contains("<script"));
            assert!(render_payment_categories(&PaymentCategoriesPage {
                brand: "Danayasa".into(),
                categories: vec![]
            })
            .contains("Belum ada kategori pembayaran aktif."));
        }
    }

    #[cfg(test)]
    mod reward_tests {
        use super::*;

        #[test]
        fn renders_public_rewards_without_stock_or_images() {
            let page = RewardsPage {
                brand: "Danayasa".into(),
                rewards: vec![PreviewReward {
                    id: 42,
                    name: "Gift <A>".into(),
                    description: "Public reward".into(),
                    category: "Merch".into(),
                    points_required: 250,
                }],
            };
            let html = render_rewards(&page);
            assert!(html.contains("Gift &lt;A&gt;"));
            assert!(html.contains("href=\"/rewards/42\""));
            assert!(html.contains("Public reward"));
            assert!(html.contains("250 poin"));
            assert!(!html.contains("stock"));
            assert!(!html.contains("imageUrl"));
            assert!(!html.contains("<img"));
            assert!(render_rewards(&RewardsPage {
                brand: "Danayasa".into(),
                rewards: vec![]
            })
            .contains("Belum ada hadiah publik."));
        }
    }
    #[test]
    fn renders_catalog_and_preserves_safe_get_filters() {
        let mut page = empty_page();
        page.categories.push(Category {
            name: "Game".into(),
            slug: "game & chill".into(),
            icon: "🎮".into(),
        });
        page.operators.push(Operator {
            name: "Example".into(),
            slug: "example".into(),
            icon: "🎮".into(),
            category_name: "Game".into(),
            category_slug: "game & chill".into(),
        });
        page.selected_category = Some("game & chill".into());
        page.search = Some("Example\" onfocus=alert(1)".into());

        let html = render_homepage(&page);

        assert!(html.contains("Example&quot; onfocus=alert(1)"));
        assert!(!html.contains("value=\"Example\" onfocus=alert(1)"));
        assert!(html.contains("href=\"/?search=Example%22%20onfocus%3Dalert%281%29\">Semua</a>"));
        assert!(html.contains(
            "href=\"/?category=game%20%26%20chill&amp;search=Example%22%20onfocus%3Dalert%281%29\""
        ));
    }
}

#[cfg(test)]
mod operator_detail_tests {
    use super::*;

    #[test]
    fn operator_detail_shows_only_public_shell_fields() {
        let page = OperatorDetailPage {
            brand: "Danayasa".into(),
            name: "Operator <A>".into(),
            category_name: "Game & Apps".into(),
            icon: "🎮".into(),
            return_category: Some("game & apps".into()),
        };
        assert!(render_operator_detail(&page)
            .contains("href=\"/operators?category=game%20%26%20apps\""));
        let html = render_operator_detail(&page);
        assert!(html.contains("Operator &lt;A&gt;"));
        assert!(html.contains("Game &amp; Apps"));
        assert!(html.contains("🎮"));
        assert!(html.contains("/products?search=Operator%20%3CA%3E"));
        for hidden in [
            "instructionImage",
            "serverOptions",
            "validationType",
            "usernameLabel",
            "Beli sekarang",
            "<script",
        ] {
            assert!(!html.contains(hidden), "unexpected {hidden}");
        }
    }
}

#[cfg(test)]
mod operator_directory_tests {
    use super::*;

    fn page() -> OperatorsPage {
        OperatorsPage {
            brand: "Danayasa".into(),
            categories: vec![Category {
                name: "Game".into(),
                slug: "game".into(),
                icon: "🎮".into(),
            }],
            operators: vec![Operator {
                name: "Operator <A>".into(),
                slug: "operator-a".into(),
                icon: "🎮".into(),
                category_name: "Game".into(),
                category_slug: "game".into(),
            }],
            selected_category: Some("game".into()),
            category_filter_invalid: false,
        }
    }

    #[test]
    fn renders_visible_operators_with_escaped_detail_links_and_filter_context() {
        let html = render_operators(&page());
        assert!(
            html.contains("Operator &lt;A&gt;"),
            "operator text escape missing"
        );
        assert!(
            html.contains("href=\"/operators/operator-a?category=game\""),
            "operator detail link/filter missing: {html}"
        );
        assert!(
            html.contains("href=\"/operators?category=game\""),
            "category filter link missing: {html}"
        );
        assert!(html.contains("aria-current=\"page\" href=\"/operators?category=game\""));
        assert_eq!(html.matches("aria-current=").count(), 1);
        assert!(!html.contains("serverOptions"), "server options leaked");
        assert!(
            !html.contains("instructionImage"),
            "instruction image leaked"
        );
        assert!(!html.contains("<script"), "script element rendered");
    }

    #[test]
    fn operator_detail_links_always_include_the_parent_category() {
        let mut data = page();
        data.selected_category = None;
        let html = render_operators(&data);
        assert!(html.contains("href=\"/operators/operator-a?category=game\""));
    }
    #[test]
    fn renders_empty_operator_state() {
        let mut data = page();
        data.operators.clear();
        assert!(render_operators(&data).contains("Belum ada operator pada kategori ini."));
        data.selected_category = None;
        assert!(render_operators(&data).contains("aria-current=\"page\" href=\"/operators\""));
        data.category_filter_invalid = true;
        assert!(!render_operators(&data).contains("aria-current="));
    }
}
