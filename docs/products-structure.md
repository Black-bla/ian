# E-Commerce Product Table Structure

A "product table" in e-commerce is rarely a single flat table in real systems. Below is a complete picture: a **generic relational schema** you'd use to build one from scratch, followed by how three major real-world platforms (**Magento, WooCommerce, Shopify**) actually implement it — since each takes a different architectural approach.

---

## 1. Generic Relational `products` Table (Core Columns)

This is the baseline structure most custom-built e-commerce systems use:

| Column | Type | Notes |
|---|---|---|
| `product_id` | INT / SERIAL (PK) | Primary key |
| `sku` | VARCHAR(64) | Unique stock-keeping unit |
| `name` | VARCHAR(255) | Product title |
| `slug` | VARCHAR(255) | URL-friendly identifier |
| `description` | TEXT | Long-form description |
| `short_description` | VARCHAR(500) | Summary/teaser |
| `price` | DECIMAL(10,2) | Base price |
| `sale_price` | DECIMAL(10,2) | Discounted price (nullable) |
| `currency` | CHAR(3) | ISO currency code |
| `stock_quantity` | INT | Inventory count |
| `stock_status` | ENUM | in_stock / out_of_stock / backorder |
| `category_id` | INT (FK) | → `categories.category_id` |
| `brand_id` | INT (FK) | → `brands.brand_id` |
| `weight` | DECIMAL | For shipping calculations |
| `dimensions` | VARCHAR / JSON | L x W x H |
| `status` | ENUM | draft / active / archived |
| `visibility` | ENUM | visible / hidden / catalog_only |
| `created_at` | TIMESTAMP | |
| `updated_at` | TIMESTAMP | |

**Why price often gets moved out:** as noted in ecommerce schema design guides, once a product has variants (size/color) with different prices, `price` is pulled out of the `products` table into a `product_variants` (or `product_skus`) table instead — a normalized products table stays lean while variant-level detail lives elsewhere.

### Related tables that complete the picture

| Table | Purpose |
|---|---|
| `categories` | Product taxonomy, often self-referencing for subcategories |
| `product_variants` / `product_skus` | Per-variant SKU, price, stock, attribute combination (e.g. Red/Large) |
| `product_attributes` | Attribute definitions (color, size, material) and their possible values |
| `product_images` / `product_gallery` | One-to-many image references |
| `product_reviews` / `product_feedback` | Ratings and reviews |
| `wishlist` / `cart_items` / `order_items` | Junction tables linking products to users, carts, and orders |
| `coupons` / `discounts` | Promotions tied to products or categories |
| `inventory` / `stock` | Sometimes split out for multi-warehouse tracking |

---

## 2. Two Competing Design Patterns for Product Attributes

Because products have wildly different attributes (a t-shirt needs size/color, a laptop needs RAM/storage), there's no single "correct" schema — the choice depends on query patterns:

| Pattern | How it works | Best for | Trade-off |
|---|---|---|---|
| **Relational (flat columns)** | Common attributes stored as real columns (`color`, `material`, `weight`) | Stable, heavily-queried, well-known attribute sets | Strong typing, fast joins, great indexing — but needs schema migrations for new attributes and produces many NULLs |
| **EAV (Entity-Attribute-Value)** | Attributes live in rows: `entity_id + attribute_id + value` | Highly variable catalogs with centrally-managed attribute definitions | Extremely flexible, no migrations — but filtering/reporting becomes join-heavy and harder to index |

A practical middle ground used by most modern platforms: keep the **top 20–50 heavily-filtered attributes** (price, brand, size, color) as typed/indexed columns, and push everything else into a flexible EAV or JSON structure.

---

## 3. Real-World Platform Implementations

### Magento — Pure EAV Model

Magento is the textbook EAV implementation:

| Table | Role |
|---|---|
| `catalog_product_entity` | The "spine" — just `entity_id`, `sku`, `type_id`, `attribute_set_id`, `created_at`, `updated_at`. No name, price, or description columns live here directly. |
| `catalog_product_entity_varchar` | String attribute values (name, meta title, etc.) |
| `catalog_product_entity_int` | Integer attribute values |
| `catalog_product_entity_decimal` | Decimal attribute values (price, weight) |
| `catalog_product_entity_text` | Long text (description) |
| `catalog_product_entity_datetime` | Date attributes |
| `eav_attribute` | Master list of all possible attributes across all entity types |
| `eav_attribute_set` / `eav_attribute_group` | Groups attributes for admin UI organization |

Every attribute value is a **row**, not a column, matched back to `catalog_product_entity` via `entity_id` and to its definition via `attribute_id`. This is maximally flexible but requires multiple joins to reconstruct a full product record.

### WooCommerce (WordPress) — Post + Meta Model

WooCommerce piggybacks on WordPress's generic content structure rather than using dedicated product columns:

| Table | Role |
|---|---|
| `wp_posts` | Products stored as `post_type = 'product'` (or `product_variation`). Holds title, description (`post_content`), status |
| `wp_postmeta` | Key-value metadata: `_price`, `_regular_price`, `_sale_price`, `_sku`, `_stock`, `_weight`, etc. |
| `wp_wc_product_meta_lookup` | A denormalized "flat" table (added in WC 3.7) that mirrors the important meta keys as real columns — built specifically so queries don't have to join through `wp_postmeta` for performance |
| `wp_terms` / `wp_term_taxonomy` / `wp_term_relationships` | Categories, tags, and product attribute taxonomies |
| `wp_woocommerce_attribute_taxonomies` | Custom global attribute definitions |

This is effectively EAV-via-WordPress: `meta_key`/`meta_value` pairs instead of dedicated typed tables, with a lookup table bolted on afterward purely for performance.

### Shopify — API Object Model (Hybrid, Schema-Abstracted)

Shopify doesn't expose raw tables — you interact through the Admin/Storefront GraphQL API, but the object model reveals the underlying structure:

| Field group | Contents |
|---|---|
| **Product core** | `id`, `title`, `description`, `vendor`, `productType`, `handle`, `status`, `tags`, `createdAt`, `updatedAt`, `publishedAt` |
| **Options** | Named option sets (e.g. "Size", "Color") that generate variants |
| **Variants** | Each variant carries its own `id`, `title`, `price`, `compareAtPrice`, `sku`, `barcode`, `inventoryItem`, `weight` — variants are where price/stock actually live, not the parent product |
| **Media** | Images and video attached to the product |
| **Metafields** | Shopify's own flexible key-value extension mechanism for custom/unstructured attributes, similar in spirit to EAV |

Shopify's model confirms the same pattern seen elsewhere: **product = shared identity/marketing data**, **variant = sellable unit with price/stock/SKU**.

---

## 4. Summary: The Common Thread

Across every implementation researched, the same architectural split recurs:

1. **A lean "core" product record** — id, name, description, status, category, timestamps
2. **A separate variant/SKU layer** — the actual sellable units with price, stock, and attribute combinations
3. **A flexible attribute layer** — either EAV (Magento), post-meta (WooCommerce), or metafields (Shopify) — for the long tail of product-specific data that doesn't justify a dedicated column
4. **Denormalized lookup/cache tables** bolted on for performance, once the flexible model gets too slow to query directly (Magento's flat catalog tables, WooCommerce's `wc_product_meta_lookup`)

If you're designing one from scratch, start with the generic relational table in Section 1, split out variants immediately, and only reach for EAV/JSON once you have a genuinely unpredictable or merchant-defined attribute set — it solves a real flexibility problem but costs you query simplicity and indexing performance.
