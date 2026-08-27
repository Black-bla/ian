use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Product {
    pub product_id: i32,
    pub sku: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub short_description: String,
    pub price: String,
    pub sale_price: Option<String>,
    pub currency: String,
    pub stock_quantity: i32,
    pub stock_status: StockStatus,
    pub category_id: i32,
    pub brand_id: i32,
    pub weight: String,
    pub dimensions: Dimensions,
    pub status: ProductStatus,
    pub visibility: ProductVisibility,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StockStatus {
    InStock,
    OutOfStock,
    Backorder,
}

impl StockStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InStock => "in_stock",
            Self::OutOfStock => "out_of_stock",
            Self::Backorder => "backorder",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "out_of_stock" => Self::OutOfStock,
            "backorder" => Self::Backorder,
            _ => Self::InStock,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Dimensions {
    pub length: String,
    pub width: String,
    pub height: String,
    pub unit: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductStatus {
    Draft,
    Active,
    Archived,
}

impl ProductStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "draft" => Self::Draft,
            "archived" => Self::Archived,
            _ => Self::Active,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductVisibility {
    Visible,
    Hidden,
    CatalogOnly,
}

impl ProductVisibility {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Visible => "visible",
            Self::Hidden => "hidden",
            Self::CatalogOnly => "catalog_only",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "hidden" => Self::Hidden,
            "catalog_only" => Self::CatalogOnly,
            _ => Self::Visible,
        }
    }
}
