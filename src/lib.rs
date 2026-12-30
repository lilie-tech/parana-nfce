//! Parse the rendered HTML from Paraná's NFC-e consultation page.
//!
//! The crate parses HTML that you have already fetched; it does not make
//! network requests. Brazilian-formatted monetary values are represented by
//! [`Decimal`], and fields omitted from a receipt are represented by `None`.
//!
//! # Example
//!
//! ```
//! use parana_nfce::parse_nfce_html;
//!
//! let html = r#"<div id="conteudo"></div>"#;
//! let receipt = parse_nfce_html(html)?;
//! assert!(receipt.products.is_empty());
//! # Ok::<(), parana_nfce::ParseError>(())
//! ```

use rust_decimal::Decimal;
use scraper::{ElementRef, Html, Selector};
use std::str::FromStr;

/// A parsed Paraná NFC-e consultation page.
#[derive(Debug, Clone, PartialEq)]
pub struct Nfce {
    /// Issuer information, when present.
    pub issuer: Option<Issuer>,
    /// Product rows in the order they appear on the receipt.
    pub products: Vec<Product>,
    /// Receipt totals. Missing values are `None`.
    pub totals: Totals,
    /// Payment rows in the order they appear on the receipt.
    pub payments: Vec<Payment>,
    /// General invoice details, when the corresponding section is present.
    pub invoice: Option<InvoiceInfo>,
    /// Access key with whitespace and non-digit characters removed.
    pub access_key: Option<String>,
    /// Consumer details, when the corresponding section is present.
    pub consumer: Option<Consumer>,
}

/// Issuer information shown at the top of the receipt.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Issuer {
    /// Issuer's display name.
    pub name: Option<String>,
    /// CNPJ as displayed on the page.
    pub cnpj: Option<String>,
    /// Issuer's address as displayed on the page.
    pub address: Option<String>,
}

/// A product line from the receipt.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Product {
    /// Product description.
    pub description: String,
    /// Product code, when present.
    pub code: Option<String>,
    /// Quantity parsed from the receipt's Brazilian-formatted number.
    pub quantity: Option<Decimal>,
    /// Unit label, such as `un`.
    pub unit: Option<String>,
    /// Unit price as a decimal number.
    pub unit_price: Option<Decimal>,
    /// Line total as a decimal number.
    pub total: Option<Decimal>,
}

/// Receipt totals. Monetary values use `Decimal` and are parsed from Brazilian
/// formatted values, such as `1.234,56`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Totals {
    /// Total number of items.
    pub item_count: Option<u32>,
    /// Sum of item values before discounts.
    pub gross_total: Option<Decimal>,
    /// Discount amount.
    pub discounts: Option<Decimal>,
    /// Amount payable.
    pub payable: Option<Decimal>,
    /// Total taxes shown as incident on the receipt.
    pub tax_burden: Option<Decimal>,
}

/// A payment method and amount.
#[derive(Debug, Clone, PartialEq)]
pub struct Payment {
    /// Payment method label as displayed on the receipt.
    pub method: String,
    /// Amount paid using this method.
    pub amount: Option<Decimal>,
}

/// General invoice information displayed on the page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InvoiceInfo {
    /// Emission type, such as `EMISSÃO NORMAL`.
    pub emission_type: Option<String>,
    /// Invoice number.
    pub number: Option<String>,
    /// Invoice series.
    pub series: Option<String>,
    /// Issue date and time as displayed on the page.
    pub issued_at: Option<String>,
    /// Authorization protocol number.
    pub authorization_protocol: Option<String>,
}

/// Consumer information, when present on the receipt.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Consumer {
    /// CPF as displayed on the page.
    pub cpf: Option<String>,
    /// Consumer's name.
    pub name: Option<String>,
}

/// Errors returned when the HTML does not look like a Paraná NFC-e page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The HTML did not contain the expected NFC-e receipt content.
    NotNfcePage,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotNfcePage => f.write_str("HTML does not contain a Paraná NFC-e receipt"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Parse the HTML content of a Paraná NFC-e consultation page.
///
/// The function parses already-fetched HTML; it does not perform network
/// requests. Fields that are absent from a receipt are returned as `None`.
///
/// # Errors
///
/// Returns [`ParseError::NotNfcePage`] if the expected receipt content is
/// missing.
///
/// # Example
///
/// ```
/// let receipt = parana_nfce::parse_nfce_html(r#"<div id="conteudo"></div>"#)?;
/// assert!(receipt.issuer.is_none());
/// # Ok::<(), parana_nfce::ParseError>(())
/// ```
pub fn parse_nfce_html(html: &str) -> Result<Nfce, ParseError> {
    let document = Html::parse_document(html);
    if select_first(&document, "#conteudo").is_none() {
        return Err(ParseError::NotNfcePage);
    }

    let issuer = select_first(&document, "#conteudo > .txtCenter").map(|element| {
        let texts = select_all_text(element, ".text");
        Issuer {
            name: select_text(element, "#u20, .txtTopo"),
            cnpj: texts.first().map(|text| value_after_colon(text)),
            address: texts.get(1).cloned(),
        }
    });

    let products = select_all(&document, "#tabResult tr")
        .into_iter()
        .filter_map(parse_product)
        .collect();

    let totals = parse_totals(&document);
    let payments = parse_payments(&document);
    let invoice = parse_invoice(&document);
    let access_key = parse_access_key(&document);
    let consumer = parse_consumer(&document);

    Ok(Nfce {
        issuer,
        products,
        totals,
        payments,
        invoice,
        access_key,
        consumer,
    })
}

fn parse_product(row: ElementRef<'_>) -> Option<Product> {
    let description = select_text(row, ".txtTit2")?;
    let code = select_text(row, ".RCod").map(|text| {
        text.trim()
            .strip_prefix("(Código:")
            .unwrap_or(&text)
            .trim()
            .trim_end_matches(')')
            .trim()
            .to_owned()
    });
    let quantity = select_text(row, ".Rqtd").and_then(|text| parse_labeled_decimal(&text));
    let unit = select_text(row, ".RUN").map(|text| value_after_colon(&text));
    let unit_price = select_text(row, ".RvlUnit").and_then(|text| parse_labeled_decimal(&text));
    let total = select_text(row, ".valor").and_then(|text| parse_decimal(&text));

    Some(Product {
        description,
        code,
        quantity,
        unit,
        unit_price,
        total,
    })
}

fn parse_totals(document: &Html) -> Totals {
    let rows = select_all(document, "#totalNota #linhaTotal");
    let value_for = |wanted: &str| {
        rows.iter().find_map(|row| {
            let label = select_text(*row, "label")?;
            if label.starts_with(wanted) {
                select_text(*row, ".totalNumb")
            } else {
                None
            }
        })
    };

    Totals {
        item_count: value_for("Qtd. total de itens:")
            .and_then(|value| value.parse::<u32>().ok()),
        gross_total: value_for("Valor total R$:").and_then(|value| parse_decimal(&value)),
        discounts: value_for("Descontos R$:").and_then(|value| parse_decimal(&value)),
        payable: value_for("Valor a pagar R$:").and_then(|value| parse_decimal(&value)),
        tax_burden: value_for("Informação dos Tributos Totais Incidentes")
            .and_then(|value| parse_decimal(&value)),
    }
}

fn parse_payments(document: &Html) -> Vec<Payment> {
    let total_labels = [
        "Qtd. total de itens:",
        "Valor total R$:",
        "Descontos R$:",
        "Valor a pagar R$:",
        "Informação dos Tributos Totais Incidentes",
    ];

    select_all(document, "#totalNota #linhaTotal")
        .into_iter()
        .filter_map(|row| {
            let method = select_text(row, "label")?;
            if total_labels.iter().any(|label| method.starts_with(label)) {
                return None;
            }
            let amount = select_text(row, ".totalNumb").and_then(|value| parse_decimal(&value));
            Some(Payment { method, amount })
        })
        .collect()
}

fn parse_invoice(document: &Html) -> Option<InvoiceInfo> {
    let section = find_collapsible_section(document, "Informações gerais da Nota")?;
    let list_item = select_first_in(section, "li")?;
    let text = element_text(list_item);
    let emission_type = select_text(list_item, "strong");

    Some(InvoiceInfo {
        emission_type,
        number: extract_between(&text, "Número:", &["Série:", "Emissão:"]),
        series: extract_between(&text, "Série:", &["Número:", "Emissão:"]),
        issued_at: extract_between(
            &text,
            "Emissão:",
            &["Protocolo de Autorização:", "Ambiente de Produção"],
        )
        .map(|value| value.trim_end_matches(" - Via Consumidor").trim().to_owned()),
        authorization_protocol: extract_between(
            &text,
            "Protocolo de Autorização:",
            &["Ambiente de Produção"],
        )
        .and_then(|value| value.split_whitespace().next().map(str::to_owned)),
    })
}

fn parse_access_key(document: &Html) -> Option<String> {
    let section = find_collapsible_section(document, "Chave de acesso")?;
    let key = select_text(section, ".chave")?;
    let normalized: String = key.chars().filter(|character| character.is_ascii_digit()).collect();
    (!normalized.is_empty()).then_some(normalized)
}

fn parse_consumer(document: &Html) -> Option<Consumer> {
    let section = find_collapsible_section(document, "Consumidor")?;
    let mut consumer = Consumer::default();
    for item in select_all_in(section, "li") {
        let text = element_text(item);
        if text.starts_with("CPF:") {
            consumer.cpf = Some(value_after_colon(&text));
        } else if text.starts_with("Nome:") {
            consumer.name = Some(value_after_colon(&text));
        }
    }
    Some(consumer)
}

fn find_collapsible_section<'a>(document: &'a Html, heading: &str) -> Option<ElementRef<'a>> {
    select_all(document, "#infos div[data-role='collapsible']")
        .into_iter()
        .find(|section| select_text(*section, "h4").as_deref() == Some(heading))
}

fn extract_between(text: &str, label: &str, following_labels: &[&str]) -> Option<String> {
    let start = text.find(label)? + label.len();
    let remainder = &text[start..];
    let end = following_labels
        .iter()
        .filter_map(|next| remainder.find(next))
        .min()
        .unwrap_or(remainder.len());
    let value = remainder[..end].trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn parse_labeled_decimal(text: &str) -> Option<Decimal> {
    parse_decimal(&value_after_colon(text))
}

fn parse_decimal(text: &str) -> Option<Decimal> {
    let value = text.trim().replace(['\u{00a0}', ' '], "");
    let normalized = if value.contains(',') {
        value.replace('.', "").replace(',', ".")
    } else {
        value
    };
    Decimal::from_str(&normalized).ok()
}

fn value_after_colon(text: &str) -> String {
    text.split_once(':')
        .map(|(_, value)| value.trim().to_owned())
        .unwrap_or_else(|| text.trim().to_owned())
}

fn element_text(element: ElementRef<'_>) -> String {
    element.text().collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn select_first<'a>(element: &'a Html, selector: &str) -> Option<ElementRef<'a>> {
    let selector = Selector::parse(selector).expect("valid CSS selector");
    element.select(&selector).next()
}

fn select_first_in<'a>(element: ElementRef<'a>, selector: &str) -> Option<ElementRef<'a>> {
    let selector = Selector::parse(selector).expect("valid CSS selector");
    element.select(&selector).next()
}

fn select_text(element: ElementRef<'_>, selector: &str) -> Option<String> {
    select_first_in(element, selector).map(element_text)
}

fn select_all<'a>(element: &'a Html, selector: &str) -> Vec<ElementRef<'a>> {
    let selector = Selector::parse(selector).expect("valid CSS selector");
    element.select(&selector).collect()
}

fn select_all_in<'a>(element: ElementRef<'a>, selector: &str) -> Vec<ElementRef<'a>> {
    let selector = Selector::parse(selector).expect("valid CSS selector");
    element.select(&selector).collect()
}

fn select_all_text(element: ElementRef<'_>, selector: &str) -> Vec<String> {
    let selector = Selector::parse(selector).expect("valid CSS selector");
    element.select(&selector).map(element_text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
        <div id="conteudo">
          <div class="txtCenter">
            <div id="u20" class="txtTopo">Mercado Exemplo</div>
            <div class="text">CNPJ: 12.345.678/0001-90</div>
            <div class="text">Rua Exemplo, 100, Centro, Curitiba, PR</div>
          </div>
          <table id="tabResult">
            <tr>
              <td><span class="txtTit2">Produto A</span>
                <span class="RCod">(Código: 123)</span>
                <span class="Rqtd"><strong>Qtde.:</strong>2</span>
                <span class="RUN"><strong>UN: </strong>un</span>
                <span class="RvlUnit"><strong>Vl. Unit.:</strong> 1.234,56</span>
              </td>
              <td><span class="valor">2.469,12</span></td>
            </tr>
          </table>
          <div id="totalNota">
            <div id="linhaTotal"><label>Qtd. total de itens:</label><span class="totalNumb">1</span></div>
            <div id="linhaTotal"><label>Valor total R$:</label><span class="totalNumb">2.469,12</span></div>
            <div id="linhaTotal"><label>Descontos R$:</label><span class="totalNumb">0,12</span></div>
            <div id="linhaTotal"><label>Valor a pagar R$:</label><span class="totalNumb">2.469,00</span></div>
            <div id="linhaTotal"><label>Dinheiro</label><span class="totalNumb">2.469,00</span></div>
          </div>
          <div id="infos">
            <div data-role="collapsible">
              <h4>Informações gerais da Nota</h4>
              <ul><li><strong>EMISSÃO NORMAL</strong>
                <strong>Número: </strong>123 <strong>Série: </strong>4
                <strong> Emissão: </strong>01/01/2026 10:00:00 - Via Consumidor
                <strong>Protocolo de Autorização: </strong>123456789 01/01/2026 10:00:01
                <strong>Ambiente de Produção</strong>
              </li></ul>
            </div>
            <div data-role="collapsible">
              <h4>Chave de acesso</h4>
              <ul><li><span class="chave">4126 0000 0000 0000 0000 0000 0000 0000 0000 0000 0000</span></li></ul>
            </div>
            <div data-role="collapsible">
              <h4>Consumidor</h4>
              <ul><li><strong>CPF: </strong>000.000.000-00</li><li><strong>Nome: </strong>Cliente Exemplo</li></ul>
            </div>
          </div>
        </div>
    "#;

    #[test]
    fn parses_products_totals_payments_and_sections() {
        let nfce = parse_nfce_html(SAMPLE).unwrap();
        let issuer = nfce.issuer.unwrap();
        assert_eq!(issuer.name.as_deref(), Some("Mercado Exemplo"));
        assert_eq!(issuer.cnpj.as_deref(), Some("12.345.678/0001-90"));
        assert_eq!(nfce.products.len(), 1);
        assert_eq!(nfce.products[0].description, "Produto A");
        assert_eq!(nfce.products[0].code.as_deref(), Some("123"));
        assert_eq!(nfce.products[0].quantity, Some(Decimal::from(2)));
        assert_eq!(nfce.products[0].unit_price, Decimal::from_str("1234.56").ok());
        assert_eq!(nfce.products[0].total, Decimal::from_str("2469.12").ok());
        assert_eq!(nfce.totals.item_count, Some(1));
        assert_eq!(nfce.totals.payable, Decimal::from_str("2469.00").ok());
        assert_eq!(nfce.payments.len(), 1);
        assert_eq!(nfce.payments[0].method, "Dinheiro");
        assert_eq!(nfce.access_key.as_deref(), Some("41260000000000000000000000000000000000000000"));
        assert_eq!(
            nfce.invoice.as_ref().and_then(|invoice| invoice.number.as_deref()),
            Some("123")
        );
        assert_eq!(nfce.consumer.as_ref().and_then(|consumer| consumer.name.as_deref()), Some("Cliente Exemplo"));
    }

    #[test]
    fn rejects_non_receipt_html() {
        assert_eq!(parse_nfce_html("<html><body>Not a receipt</body></html>"), Err(ParseError::NotNfcePage));
    }
}
