use sqlx::{PgPool, Row, postgres::PgPoolOptions};

use crate::models::product::{Dimensions, Product, ProductStatus, ProductVisibility, StockStatus};

#[derive(Clone)]
pub struct ProductDb {
    pool: PgPool,
}

impl ProductDb {
    pub async fn connect(database_url: &str) -> Result<Self, sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(database_url)
            .await?;

        let db = Self { pool };
        db.create_table().await?;
        db.seed().await?;

        Ok(db)
    }

    pub async fn all(&self) -> Result<Vec<Product>, sqlx::Error> {
        let rows = sqlx::query(
            r#"
            SELECT
                product_id, sku, name, slug, description, short_description,
                price, sale_price, currency, stock_quantity, stock_status,
                category_id, brand_id, weight, dimension_length, dimension_width,
                dimension_height, dimension_unit, status, visibility,
                created_at::text AS created_at, updated_at::text AS updated_at
            FROM products
            ORDER BY product_id
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(product_from_row).collect())
    }

    pub async fn find_by_id(&self, product_id: i32) -> Result<Option<Product>, sqlx::Error> {
        let row = sqlx::query(
            r#"
            SELECT
                product_id, sku, name, slug, description, short_description,
                price, sale_price, currency, stock_quantity, stock_status,
                category_id, brand_id, weight, dimension_length, dimension_width,
                dimension_height, dimension_unit, status, visibility,
                created_at::text AS created_at, updated_at::text AS updated_at
            FROM products
            WHERE product_id = $1
            ORDER BY product_id
            "#,
        )
        .bind(product_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(product_from_row))
    }

    pub async fn create(&self, product: Product) -> Result<Product, sqlx::Error> {
        let row = sqlx::query(
            r#"
            INSERT INTO products (
                product_id, sku, name, slug, description, short_description,
                price, sale_price, currency, stock_quantity, stock_status,
                category_id, brand_id, weight, dimension_length, dimension_width,
                dimension_height, dimension_unit, status, visibility
            )
            VALUES (
                COALESCE(NULLIF($1, 0), (SELECT COALESCE(MAX(product_id), 0) + 1 FROM products)),
                $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14,
                $15, $16, $17, $18, $19, $20
            )
            RETURNING
                product_id, sku, name, slug, description, short_description,
                price, sale_price, currency, stock_quantity, stock_status,
                category_id, brand_id, weight, dimension_length, dimension_width,
                dimension_height, dimension_unit, status, visibility,
                created_at::text AS created_at, updated_at::text AS updated_at
            "#,
        )
        .bind(product.product_id)
        .bind(product.sku)
        .bind(product.name)
        .bind(product.slug)
        .bind(product.description)
        .bind(product.short_description)
        .bind(product.price)
        .bind(product.sale_price)
        .bind(product.currency)
        .bind(product.stock_quantity)
        .bind(product.stock_status.as_str())
        .bind(product.category_id)
        .bind(product.brand_id)
        .bind(product.weight)
        .bind(product.dimensions.length)
        .bind(product.dimensions.width)
        .bind(product.dimensions.height)
        .bind(product.dimensions.unit)
        .bind(product.status.as_str())
        .bind(product.visibility.as_str())
        .fetch_one(&self.pool)
        .await?;

        Ok(product_from_row(row))
    }

    pub async fn update(
        &self,
        product_id: i32,
        product: Product,
    ) -> Result<Option<Product>, sqlx::Error> {
        let row = sqlx::query(
            r#"
            UPDATE products
            SET
                sku = $2,
                name = $3,
                slug = $4,
                description = $5,
                short_description = $6,
                price = $7,
                sale_price = $8,
                currency = $9,
                stock_quantity = $10,
                stock_status = $11,
                category_id = $12,
                brand_id = $13,
                weight = $14,
                dimension_length = $15,
                dimension_width = $16,
                dimension_height = $17,
                dimension_unit = $18,
                status = $19,
                visibility = $20,
                updated_at = NOW()
            WHERE product_id = $1
            RETURNING
                product_id, sku, name, slug, description, short_description,
                price, sale_price, currency, stock_quantity, stock_status,
                category_id, brand_id, weight, dimension_length, dimension_width,
                dimension_height, dimension_unit, status, visibility,
                created_at::text AS created_at, updated_at::text AS updated_at
            "#,
        )
        .bind(product_id)
        .bind(product.sku)
        .bind(product.name)
        .bind(product.slug)
        .bind(product.description)
        .bind(product.short_description)
        .bind(product.price)
        .bind(product.sale_price)
        .bind(product.currency)
        .bind(product.stock_quantity)
        .bind(product.stock_status.as_str())
        .bind(product.category_id)
        .bind(product.brand_id)
        .bind(product.weight)
        .bind(product.dimensions.length)
        .bind(product.dimensions.width)
        .bind(product.dimensions.height)
        .bind(product.dimensions.unit)
        .bind(product.status.as_str())
        .bind(product.visibility.as_str())
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(product_from_row))
    }

    pub async fn delete(&self, product_id: i32) -> Result<bool, sqlx::Error> {
        let result = sqlx::query("DELETE FROM products WHERE product_id = $1")
            .bind(product_id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    async fn create_table(&self) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS products (
                product_id INTEGER PRIMARY KEY,
                sku VARCHAR(64) NOT NULL UNIQUE,
                name VARCHAR(255) NOT NULL,
                slug VARCHAR(255) NOT NULL UNIQUE,
                description TEXT NOT NULL,
                short_description VARCHAR(500) NOT NULL,
                price TEXT NOT NULL,
                sale_price TEXT,
                currency CHAR(3) NOT NULL,
                stock_quantity INTEGER NOT NULL,
                stock_status VARCHAR(20) NOT NULL,
                category_id INTEGER NOT NULL,
                brand_id INTEGER NOT NULL,
                weight TEXT NOT NULL,
                dimension_length TEXT NOT NULL,
                dimension_width TEXT NOT NULL,
                dimension_height TEXT NOT NULL,
                dimension_unit VARCHAR(10) NOT NULL DEFAULT 'cm',
                status VARCHAR(20) NOT NULL,
                visibility VARCHAR(20) NOT NULL,
                created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
                updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn seed(&self) -> Result<(), sqlx::Error> {
        for product in sample_products() {
            sqlx::query(
                r#"
                INSERT INTO products (
                    product_id, sku, name, slug, description, short_description,
                    price, sale_price, currency, stock_quantity, stock_status,
                    category_id, brand_id, weight, dimension_length, dimension_width,
                    dimension_height, dimension_unit, status, visibility,
                    created_at, updated_at
                )
                VALUES (
                    $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13,
                    $14, $15, $16, $17, $18, $19, $20, $21::timestamptz, $22::timestamptz
                )
                ON CONFLICT (product_id) DO NOTHING
                "#,
            )
            .bind(product.product_id)
            .bind(product.sku)
            .bind(product.name)
            .bind(product.slug)
            .bind(product.description)
            .bind(product.short_description)
            .bind(product.price)
            .bind(product.sale_price)
            .bind(product.currency)
            .bind(product.stock_quantity)
            .bind(product.stock_status.as_str())
            .bind(product.category_id)
            .bind(product.brand_id)
            .bind(product.weight)
            .bind(product.dimensions.length)
            .bind(product.dimensions.width)
            .bind(product.dimensions.height)
            .bind(product.dimensions.unit)
            .bind(product.status.as_str())
            .bind(product.visibility.as_str())
            .bind(product.created_at)
            .bind(product.updated_at)
            .execute(&self.pool)
            .await?;
        }

        Ok(())
    }
}

fn product_from_row(row: sqlx::postgres::PgRow) -> Product {
    Product {
        product_id: row.get("product_id"),
        sku: row.get("sku"),
        name: row.get("name"),
        slug: row.get("slug"),
        description: row.get("description"),
        short_description: row.get("short_description"),
        price: row.get("price"),
        sale_price: row.get("sale_price"),
        currency: row.get("currency"),
        stock_quantity: row.get("stock_quantity"),
        stock_status: StockStatus::from_db(row.get::<String, _>("stock_status").as_str()),
        category_id: row.get("category_id"),
        brand_id: row.get("brand_id"),
        weight: row.get("weight"),
        dimensions: Dimensions {
            length: row.get("dimension_length"),
            width: row.get("dimension_width"),
            height: row.get("dimension_height"),
            unit: row.get("dimension_unit"),
        },
        status: ProductStatus::from_db(row.get::<String, _>("status").as_str()),
        visibility: ProductVisibility::from_db(row.get::<String, _>("visibility").as_str()),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

fn sample_products() -> Vec<Product> {
    vec![
        product(
            1,
            "ELC-LTP-14-PRO",
            "NovaBook Pro 14",
            "novabook-pro-14",
            "A compact aluminum laptop with a bright 14-inch display, long battery life, and fast NVMe storage for everyday work.",
            "Portable 14-inch productivity laptop.",
            "1299.00",
            Some("1199.00"),
            "USD",
            24,
            StockStatus::InStock,
            10,
            100,
            "1.35",
            dimensions("31.2", "22.1", "1.55"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            2,
            "AUD-HDP-WL-01",
            "AeroSound Wireless Headphones",
            "aerosound-wireless-headphones",
            "Over-ear wireless headphones with active noise cancellation, multipoint Bluetooth, and 40-hour playback.",
            "Noise-cancelling wireless headphones.",
            "249.00",
            Some("199.00"),
            "USD",
            58,
            StockStatus::InStock,
            11,
            101,
            "0.28",
            dimensions("18.0", "16.5", "8.0"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            3,
            "HOM-CFE-GR-02",
            "BaristaGo Burr Grinder",
            "baristago-burr-grinder",
            "A stainless steel burr grinder with 40 grind settings for espresso, pour-over, and cold brew.",
            "Precision coffee burr grinder.",
            "159.00",
            None,
            "USD",
            17,
            StockStatus::InStock,
            12,
            102,
            "2.80",
            dimensions("12.0", "18.5", "34.0"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            4,
            "FIT-WCH-GPS-03",
            "PulseTrack GPS Watch",
            "pulsetrack-gps-watch",
            "A lightweight fitness watch with GPS routes, heart-rate tracking, sleep insights, and water resistance.",
            "GPS fitness watch with health tracking.",
            "329.00",
            Some("289.00"),
            "USD",
            0,
            StockStatus::Backorder,
            13,
            103,
            "0.05",
            dimensions("4.4", "4.4", "1.2"),
            ProductStatus::Active,
            ProductVisibility::CatalogOnly,
        ),
        product(
            5,
            "KIT-PAN-CI-10",
            "IronCraft Cast Pan",
            "ironcraft-cast-pan",
            "Pre-seasoned cast iron skillet with even heat retention for searing, baking, and stovetop cooking.",
            "Durable pre-seasoned cast iron pan.",
            "49.00",
            None,
            "USD",
            73,
            StockStatus::InStock,
            14,
            104,
            "2.90",
            dimensions("42.0", "26.0", "5.0"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            6,
            "APP-JKT-RN-07",
            "CloudShell Rain Jacket",
            "cloudshell-rain-jacket",
            "A breathable waterproof shell jacket with sealed seams, adjustable hood, and packable storage pocket.",
            "Packable waterproof rain jacket.",
            "119.00",
            Some("89.00"),
            "USD",
            36,
            StockStatus::InStock,
            15,
            105,
            "0.42",
            dimensions("30.0", "24.0", "4.0"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            7,
            "OFF-CHR-ERG-12",
            "AlignPro Ergonomic Chair",
            "alignpro-ergonomic-chair",
            "Task chair with adjustable lumbar support, breathable mesh, and synchronized recline for long work sessions.",
            "Adjustable ergonomic office chair.",
            "399.00",
            Some("349.00"),
            "USD",
            12,
            StockStatus::InStock,
            16,
            106,
            "18.50",
            dimensions("68.0", "64.0", "110.0"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            8,
            "GAM-KBD-MCH-60",
            "Strike60 Mechanical Keyboard",
            "strike60-mechanical-keyboard",
            "Compact hot-swappable mechanical keyboard with RGB lighting, PBT keycaps, and low-latency USB-C.",
            "Compact RGB mechanical keyboard.",
            "139.00",
            None,
            "USD",
            41,
            StockStatus::InStock,
            17,
            107,
            "0.71",
            dimensions("29.5", "10.5", "3.8"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            9,
            "PET-FDR-AUT-04",
            "MealMate Smart Feeder",
            "mealmate-smart-feeder",
            "Programmable pet feeder with portion control, schedule memory, and app-based feeding logs.",
            "Programmable smart pet feeder.",
            "129.00",
            Some("109.00"),
            "USD",
            0,
            StockStatus::OutOfStock,
            18,
            108,
            "1.60",
            dimensions("22.0", "19.0", "32.0"),
            ProductStatus::Archived,
            ProductVisibility::Hidden,
        ),
        product(
            10,
            "CAM-SEC-2K-05",
            "WatchTower 2K Security Camera",
            "watchtower-2k-security-camera",
            "Indoor security camera with 2K video, person detection, two-way audio, and encrypted local storage support.",
            "2K indoor security camera.",
            "89.00",
            None,
            "USD",
            92,
            StockStatus::InStock,
            19,
            109,
            "0.31",
            dimensions("7.5", "7.5", "11.0"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            11,
            "BAG-TRV-CBN-35",
            "RoamLite Cabin Backpack",
            "roamlite-cabin-backpack",
            "Carry-on backpack with clamshell opening, padded laptop sleeve, water-resistant fabric, and hidden passport pocket.",
            "Carry-on travel backpack.",
            "149.00",
            Some("129.00"),
            "USD",
            28,
            StockStatus::InStock,
            20,
            110,
            "1.10",
            dimensions("50.0", "32.0", "20.0"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            12,
            "BEA-DRY-ION-01",
            "SilkFlow Ionic Hair Dryer",
            "silkflow-ionic-hair-dryer",
            "Lightweight ionic hair dryer with magnetic concentrator, heat control, and quiet brushless motor.",
            "Fast ionic hair dryer.",
            "179.00",
            None,
            "USD",
            19,
            StockStatus::InStock,
            21,
            111,
            "0.62",
            dimensions("24.0", "8.0", "27.0"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            13,
            "TOY-STEM-BOT-08",
            "CircuitBot STEM Kit",
            "circuitbot-stem-kit",
            "Beginner robotics kit with snap-together parts, sensors, motors, and guided coding projects.",
            "Robotics STEM learning kit.",
            "79.00",
            Some("69.00"),
            "USD",
            44,
            StockStatus::InStock,
            22,
            112,
            "0.95",
            dimensions("32.0", "23.0", "8.5"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
        product(
            14,
            "GAR-PLN-HRB-06",
            "FreshPatch Herb Planter",
            "freshpatch-herb-planter",
            "Self-watering countertop herb planter with three pods, water-level window, and recycled plastic body.",
            "Self-watering herb planter.",
            "59.00",
            None,
            "USD",
            33,
            StockStatus::InStock,
            23,
            113,
            "1.25",
            dimensions("38.0", "14.0", "13.0"),
            ProductStatus::Draft,
            ProductVisibility::Hidden,
        ),
        product(
            15,
            "MUS-SPK-BT-09",
            "RoomWave Bluetooth Speaker",
            "roomwave-bluetooth-speaker",
            "Portable Bluetooth speaker with room-filling audio, IP67 water resistance, and stereo pairing.",
            "Water-resistant Bluetooth speaker.",
            "99.00",
            Some("79.00"),
            "USD",
            66,
            StockStatus::InStock,
            24,
            114,
            "0.74",
            dimensions("19.0", "7.0", "7.0"),
            ProductStatus::Active,
            ProductVisibility::Visible,
        ),
    ]
}

#[allow(clippy::too_many_arguments)]
fn product(
    product_id: i32,
    sku: &str,
    name: &str,
    slug: &str,
    description: &str,
    short_description: &str,
    price: &str,
    sale_price: Option<&str>,
    currency: &str,
    stock_quantity: i32,
    stock_status: StockStatus,
    category_id: i32,
    brand_id: i32,
    weight: &str,
    dimensions: Dimensions,
    status: ProductStatus,
    visibility: ProductVisibility,
) -> Product {
    Product {
        product_id,
        sku: sku.to_owned(),
        name: name.to_owned(),
        slug: slug.to_owned(),
        description: description.to_owned(),
        short_description: short_description.to_owned(),
        price: price.to_owned(),
        sale_price: sale_price.map(str::to_owned),
        currency: currency.to_owned(),
        stock_quantity,
        stock_status,
        category_id,
        brand_id,
        weight: weight.to_owned(),
        dimensions,
        status,
        visibility,
        created_at: "2026-08-27T00:00:00Z".to_owned(),
        updated_at: "2026-08-27T00:00:00Z".to_owned(),
    }
}

fn dimensions(length: &str, width: &str, height: &str) -> Dimensions {
    Dimensions {
        length: length.to_owned(),
        width: width.to_owned(),
        height: height.to_owned(),
        unit: "cm".to_owned(),
    }
}
