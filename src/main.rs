use thirtyfour::prelude::*;

use regex::Regex;


use std::time::{Duration, Instant};
use std::thread::sleep;


type CastomError = Box<dyn std::error::Error + Send + Sync>;


const PERIODS: [&str; 4] = ["3 мес", "6 мес", "12 мес", "24 мес"];


async fn load_cities(driver: &WebDriver) -> Result<Vec<String>, CastomError> {
    let cities_button = driver.find(By::Css("button[class='h-link']")).await?;
    cities_button.click().await?;

    let switcher = driver.find(By::ClassName("city-switcher")).await?;

    let data = switcher.find(By::ClassName("city-modal")).await?;

    let data_all = data.find(By::ClassName("city-lists-all")).await?;

    println!("data_all: {:#?}", data_all.handle.source().await?);

    let cells = data_all.find_all(By::ClassName("city-list")).await?;

    println!("cells len: {}", cells.len());

    let mut cities_raw = Vec::new();

    for cell in cells {
        cities_raw.push(cell.find(By::ClassName("city-list-link")).await?);
    }

    let mut city_names: Vec<String> = Vec::new();

    for city in cities_raw {
        if city_names.contains(&city.text().await?) {
            continue;
        }
        city_names.push(city.text().await?);
    }

    println!("len: {}", city_names.len());

    let mut urls = Vec::new();
    let mut seen = Vec::new();

    for name in city_names {
        println!("url len: {}", urls.len());
        if !seen.contains(&name.clone()) {
            seen.push(name.clone());
            let xpath = format!(r#"//span[@class='city-list-link' and text()='{}']"#, name);
            let city_element = driver.find(By::XPath(&xpath)).await?;

            city_element.scroll_into_view().await?;

            driver.action_chain().click_element(&city_element).perform().await?;

            let url = driver.current_url().await?;
            urls.push(url.to_string());

            let cities_button = driver.find(By::Css("button[class='h-link']")).await?;
            cities_button.click().await?;
        }
    }

    Ok(urls)
}


async fn load_categorys(driver: &WebDriver) -> Result<Vec<Category>, CastomError> {
    let mut categorys: Vec<Category> = Vec::new();

    let catalog_button = driver.find(By::Css("button[class='h-button-new h-button-new--success h-button-new--primary h-button-new--l']")).await?;
    catalog_button.click().await?;

    let mut first_level = driver.find_all(By::Css(".category-item-first-level__text")).await?;

    while first_level == [] {
        first_level = driver.find_all(By::Css(".category-item-first-level__text")).await?;
    }

    for first_level_elem in first_level {
        let mut children_for_first: Vec<Category> = Vec::new();

        first_level_elem.scroll_into_view().await?;

        driver.action_chain().move_to_element_center(&first_level_elem).perform().await?;
        let second_level = driver.find_all(By::Css(".category-item-second-level__text")).await?;
        while second_level == [] && first_level_elem.text().await?.trim() != "Сделано в Казахстане" { 
            //TODO: заранее спарсить колличество элементов и пройтись строго по элементам,
            //колличество которых > 0
            println!("name: {}", first_level_elem.text().await?);
            let second_level = driver.find_all(By::Css(".category-item-second-level__text")).await?;
        }

        for second_level_elem in second_level {
            let mut children_for_second: Vec<Category> = Vec::new();

            second_level_elem.scroll_into_view().await?;

            driver.action_chain().move_to_element_center(&second_level_elem).perform().await?;
            let mut third_level = driver.find_all(By::Css(".category-item-third-level")).await?;

            while third_level == [] {
                println!("still waiting");
                third_level = driver.find_all(By::Css(".category-item-third-level")).await?;
            }

            for third_level_elem in third_level {
                children_for_second.push(Category {
                    id: "".to_string(),
                    name: third_level_elem.text().await?,
                    level: 2,
                    children: Vec::new(),
                });
            }

            children_for_first.push(Category {
                id: "".to_string(),
                name: second_level_elem.text().await?,
                level: 1,
                children: children_for_second,
            });
        }

        categorys.push(Category {
            id: "".to_string(),
            name: first_level_elem.text().await?,
            level: 0,
            children: children_for_first,
        });
    }

    Ok(categorys)
}


#[derive(Clone, Debug)]
struct Category {
    id: String,
    name: String,
    level: u8,
    children: Vec<Category>,
}


fn is_browsed(driver: &WebDriver) -> Result<(), CastomError> {
    Ok(())
}


async fn process_products_promotion(driver: &WebDriver, url: &str) -> Result<(), CastomError> {
    driver.goto(url).await?;
    sleep(Duration::from_millis(10000));

    match driver.find(By::Id("filter-IS_SPECIAL_OFFER")).await {
        Ok(element) => {
            let button = element.find(By::ClassName("slider")).await?;
            button.scroll_into_view().await?;
            button.click().await?;
            sleep(Duration::from_millis(10000));
        }
        Err(_) => {},
    }

    let amount = driver.find(By::ClassName("category-page-title__amount-inline")).await?.text().await?;
    let mut cards = driver.find_all(By::Css(".h-product-card.category-page-product")).await?;
  
    let amount = amount.replace(" ", "");

    let ind_raw = amount.find("т");

    let ind = match ind_raw {
        Some(value) => value,
        None => {
            eprintln!("error getting amount in: {url}");
            amount.len()
        }
    };

    let amount: usize = amount[..ind].parse().unwrap();

    println!("amount: {amount}");
    sleep(Duration::from_millis(2000));

    while cards.len() != amount {
        println!("cards len: {}", cards.len());
        let last = cards.last().unwrap();
        last.scroll_into_view().await?;
    
        cards = driver.find_all(By::Css(".h-product-card.category-page-product")).await?;
    }

    println!("cards len: {}", cards.len());

    let mut products: Vec<Product> = Vec::new();

    for card in cards {
        let name: String = card.find(By::ClassName("h-product-card__title")).await?.text().await?;
        let cost: f64 = card.find(By::ClassName("h-product-card__price")).await?.text().await?.replace("₸", "").replace(" ", "").parse().unwrap();
        let url: String;
        if let Ok(Some(href)) = card.attr("href").await {
            url = href;
        } else {
            panic!("cant get href from element");
        }
        let stats = ProductStats::new();
        products.push(Product{
            name,
            cost,
            url,
            stats,
        });
    }

    for product in &mut products {
        let url_product = format!("https://halykmarket.kz{}", product.url);
        driver.goto(&url_product).await?;
        let article_span = driver
            .find(By::XPath(r#"//span[text()='Артикул: ']/following-sibling::span[1]"#))
            .await;

        let mut sku: u64 = match article_span {
            Ok(ref span) => {
                let text = span.text().await?;
                text.parse().unwrap()
            }
            Err(_) => {
                eprintln!("Не найден span с артикулом");
                0
            }
        };
        if sku == 0 {
            driver.goto(&url_product).await?;
            sleep(Duration::from_millis(2000));
            sku = match article_span {
                Ok(span) => {
                    let text = span.text().await?;
                    text.parse().unwrap()
                }
                Err(_) => {
                    eprintln!("Не найден span с артикулом");
                    0
                }
            };
        }
        let brand = match driver.find(By::ClassName("product-summary__value")).await {
            Ok(element) => {
                element.text().await.unwrap_or_else(|_| "-".to_string())
            }
            Err(_) => "-".to_string(),
        };
        let breadcrumbs = driver.find(By::ClassName("breadcrumbs-wrapper")).await?.find_all(By::ClassName("breadcrumb")).await?;
        let category_1 = breadcrumbs[1].find(By::ClassName("breadcrumb--link")).await?.text().await?;
        let category_2 = breadcrumbs[2].find(By::ClassName("breadcrumb--link")).await?.text().await?;
        let category_3 = breadcrumbs[3].find(By::ClassName("breadcrumb--link")).await?.text().await?;

        let payment_tabs = driver.find_all(By::ClassName("h-offers-payment-tab")).await?;
        let val1 = "Картой".to_string();
        let val2 = "В рассрочку".to_string();
        let val3 = "В кредит".to_string();
        for tab in &payment_tabs {
            match tab.find(By::ClassName("h-offers-payment-tab__title")).await?.text().await? {
                val1 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000));
                    }
                    let mut offers = driver.find_all(By::ClassName("h-offer-card")).await?;
                    while offers == [] {
                        offers = driver.find_all(By::ClassName("h-offer-card")).await?;
                    }
                    let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                    let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                    let discount_on_card = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                        Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                        Err(_) => "-".to_string(),
                    };
                    let bonuses = match offers[0].find(By::ClassName("h-offer-card__bonuses")).await {
                        Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                        Err(_) => "-".to_string(),
                    };
                    let count = offers.len();
                    let rating: f64 = match driver.find(By::ClassName("product-summary__rating-average")).await {
                        Ok(element) => element.text().await?.parse().unwrap(),
                        Err(_) => 0.0,
                    };
                    let reviews_count = match driver.find(By::ClassName("product-summary__rating-reviews")).await {
                        Ok(element) => element.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap(),
                        Err(_) => 0,
                    };
                    let mut data_last_review = "-".to_string();
                    if reviews_count > 0 {
                        if let Ok(description_box) = driver.find(By::ClassName("description-card")).await {
                            if let Ok(characteristics_row) = description_box.find(By::ClassName("h-chips-stack__row")).await {
                                let buttons = characteristics_row
                                    .find_all(By::ClassName("h-chip.h-chip--desktop"))
                                    .await?;

                                for button in buttons {
                                    if button.find(By::ClassName("h-chip__text")).await?.text().await? == "Отзывы".to_string() {
                                        button.click().await?;
                                        sleep(Duration::from_millis(2000));
                                        break;
                                    }
                                }
                            }
                        }
                        let date = driver.find_all(By::ClassName("review-wrapper__rating-wrapper__date")).await?[0].text().await?;
                        let clean = date.trim().replace(" г.", "");
                        
                        let parts: Vec<&str> = clean.split_whitespace().collect();
                        if parts.len() != 3 {
                            data_last_review = "-".to_string();
                        } else {
                            let day: u32 = parts[0].parse::<u32>().unwrap();
                            let year: u32 = parts[2].parse::<u32>().unwrap();

                            let month = match parts[1] {
                                "января" => 1,
                                "февраля" => 2,
                                "марта" => 3,
                                "апреля" => 4,
                                "мая" => 5,
                                "июня" => 6,
                                "июля" => 7,
                                "августа" => 8,
                                "сентября" => 9,
                                "октября" => 10,
                                "ноября" => 11,
                                "декабря" => 12,
                                _ => 0,
                            };
                            data_last_review = format!("{}.{}.{}", day, month, year);
                        }
                    }

                    if let Ok(description_box) = driver.find(By::ClassName("description-card")).await {
                        if let Ok(characteristics_row) = description_box.find(By::ClassName("h-chips-stack__row")).await {
                            let buttons = characteristics_row
                                .find_all(By::ClassName("h-chip.h-chip--desktop"))
                                .await?;

                            let mut is_clicked = false;

                            for button in buttons {
                                if button.find(By::ClassName("h-chip__text")).await?.text().await? == "Характеристики".to_string() {
                                    button.click().await?;
                                    sleep(Duration::from_millis(2000));
                                    is_clicked = true;
                                    break;
                                }
                            }

                            if is_clicked {
                                let information_box = driver
                                    .find(By::ClassName("specs-wrapper__specs"))
                                    .await?;
                        
                                let informations = information_box
                                    .find_all(By::ClassName("product-summary"))
                                    .await?;
                        
                                let mut characteristics_all = String::new();
                        
                                for information in informations {
                                    let mut characteristics = String::new();
                                    let title = information
                                        .find(By::ClassName("product-summary__title"))
                                        .await?
                                        .text()
                                        .await?;
                                    characteristics = format!("{}{}:", characteristics, title);
                        
                                    let li_data = information
                                        .find_all(By::ClassName("product-summary__item"))
                                        .await?;
                        
                                    for data in li_data {
                                        let characteristics_name = data
                                            .find(By::ClassName("product-summary__name"))
                                            .await?;
                        
                                        let inner_span = characteristics_name.find(By::Tag("span")).await?;
                                        let name = inner_span.text().await?;
                                        let text = data
                                            .find(By::ClassName("product-summary__value"))
                                            .await?
                                            .text()
                                            .await?;
                                        characteristics = format!("{}{}:{};", characteristics, name, text);
                                    }
                        
                                    characteristics_all.push_str(&characteristics);
                                }
                                product.stats.characteristics = characteristics_all;
                            }
                        }
                    }

                    product.stats.seller_card = seller;
                    product.stats.price_card = min_price;
                    product.stats.discount_on_card = discount_on_card;
                    product.stats.bonuses = bonuses;
                    product.stats.number_of_sallers_card = count as u64;
                    product.stats.rating = rating;
                    product.stats.number_of_reviews = reviews_count;
                    product.stats.data_last_review = data_last_review; //TODO: Подправить момент,
                                                                       //что на странице сначала
                                                                       //одна дата, а потом другая.

                    let button = driver.find(By::Css("button[class='h-chip']")).await?;
                    button.click().await?;
                    sleep(Duration::from_millis(2000));

                    let mut offers = driver.find_all(By::ClassName("h-offer-card")).await?;

                    if offers.len() != 0 {
                        let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                        let discount_on_card = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let bonuses = match offers[0].find(By::ClassName("h-offer-card__bonuses")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let count = offers.len();

                        product.stats.official_partner_card = seller;
                        product.stats.official_partner_price = min_price;
                        product.stats.official_partner_discount = discount_on_card;
                        product.stats.official_partner_bonuses = bonuses;
                        product.stats.number_of_official_sallers = count as u64;
                    }

                    button.click().await?;
                    sleep(Duration::from_millis(1000));
                },
                val2 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000)); //TODO: убрать ожидание в 10 сек и
                                                             //сделать его через ожидание полей или
                                                             //просто js ответа, если возможно
                        println!("AAA");
                    }
                    println!("AAA");
                    let period_pays = driver.find_all(By::ClassName("h-chip")).await?;
                    println!("period days len: {}", period_pays.len());
                    for period in period_pays {
                        if !PERIODS.contains(&period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str()) {
                            println!("period: {}", period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str());
                            continue;
                        }
                        period.click().await?;
                        let window = driver.find(By::ClassName("h-offers__list")).await?;
                        let offers = window.find_all(By::ClassName("h-offer-card")).await?;
                        println!("offers len: {}", offers.len());
                        let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                        let discount = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let count = offers.len();

                        match period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str() {
                            "3 мес" => {
                                product.stats.price_installments_3 = min_price;
                                product.stats.seller_installments_3 = seller;
                                product.stats.discount_on_installments_3 = discount;
                                product.stats.number_of_sallers_installments_3 = count as u64;
                            },
                            "6 мес" => {
                                product.stats.price_installments_6 = min_price;
                                product.stats.seller_installments_6 = seller;
                                product.stats.discount_on_installments_6 = discount;
                                product.stats.number_of_sallers_installments_6 = count as u64;
                            },
                            "12 мес" => {
                                product.stats.price_installments_12 = min_price;
                                product.stats.seller_installments_12 = seller;
                                product.stats.discount_on_installments_12 = discount;
                                product.stats.number_of_sallers_installments_12 = count as u64;
                            },
                            "24 мес" => {
                                product.stats.price_installments_24 = min_price;
                                product.stats.seller_installments_24 = seller;
                                product.stats.discount_on_installments_24 = discount;
                                product.stats.number_of_sallers_installments_24 = count as u64;
                            },
                            &_ => panic!("WTF"),
                        }
                    }
                },
                val3 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000));
                        println!("AAA");
                    }
                    println!("AAA");
                    let period_pays = driver.find_all(By::ClassName("h-chip")).await?;
                    println!("period days len: {}", period_pays.len()); //TODO: проверить проходку
                                                                        //по периодам
                    period_pays[0].click().await?;
                    let mut seller = driver.find(By::ClassName("h-offers__list")).await?.find_all(By::ClassName("h-offer-card")).await?[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                    let mut min_price: u64 = driver.find(By::ClassName("h-offers__list")).await?.find_all(By::ClassName("h-offer-card")).await?[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap();
                    let mut count = 0;
                    for period in period_pays {
                        period.click().await?;
                        let window = driver.find(By::ClassName("h-offers__list")).await?;
                        let offers = window.find_all(By::ClassName("h-offer-card")).await?;
                        println!("offers len: {}", offers.len());
                        let new_seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let last_price = min_price.clone();
                        min_price = std::cmp::min(min_price, offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap());
                        if min_price != last_price {
                            seller = new_seller;
                            count = offers.len();
                        }
                    }
                    product.stats.seller_credit = seller;
                    product.stats.price_credit = min_price;
                    product.stats.number_of_sallers_credit = count as u64;
                },
            }
        }

        product.stats.sku = sku;
        product.stats.brand = brand;
        product.stats.category_1 = category_1;
        product.stats.category_2 = category_2;
        product.stats.category_3 = category_3;
    }

    println!("products: {:#?}", products);

    Ok(())
}

async fn process_products(driver: &WebDriver, url: &str) -> Result<(), CastomError> {
    driver.goto(url).await?;
    sleep(Duration::from_millis(10000));

    let amount = driver.find(By::ClassName("category-page-title__amount-inline")).await?.text().await?;
    let mut cards = driver.find_all(By::Css(".h-product-card.category-page-product")).await?;
  
    let amount = amount.replace(" ", "");

    let ind_raw = amount.find("т");

    let ind = match ind_raw {
        Some(value) => value,
        None => {
            eprintln!("error getting amount in: {url}");
            amount.len()
        }
    };

    let amount: usize = amount[..ind].parse().unwrap();

    println!("amount: {amount}");
    sleep(Duration::from_millis(2000));

    while cards.len() != amount {
        println!("cards len: {}", cards.len());
        let last = cards.last().unwrap();
        last.scroll_into_view().await?;
    
        cards = driver.find_all(By::Css(".h-product-card.category-page-product")).await?;
    }

    println!("cards len: {}", cards.len());

    let mut products: Vec<Product> = Vec::new();

    for card in cards {
        let name: String = card.find(By::ClassName("h-product-card__title")).await?.text().await?;
        let cost: f64 = card.find(By::ClassName("h-product-card__price")).await?.text().await?.replace("₸", "").replace(" ", "").parse().unwrap();
        let url: String;
        if let Ok(Some(href)) = card.attr("href").await {
            url = href;
        } else {
            panic!("cant get href from element");
        }
        let stats = ProductStats::new();
        products.push(Product{
            name,
            cost,
            url,
            stats,
        });
    }

    for product in &mut products {
        let url_product = format!("https://halykmarket.kz{}", product.url);
        driver.goto(&url_product).await?;
        let article_span = driver
            .find(By::XPath(r#"//span[text()='Артикул: ']/following-sibling::span[1]"#))
            .await;

        let mut sku: u64 = match article_span {
            Ok(ref span) => {
                let text = span.text().await?;
                text.parse().unwrap()
            }
            Err(_) => {
                eprintln!("Не найден span с артикулом");
                0
            }
        };
        if sku == 0 {
            driver.goto(&url_product).await?;
            sleep(Duration::from_millis(2000));
            sku = match article_span {
                Ok(span) => {
                    let text = span.text().await?;
                    text.parse().unwrap()
                }
                Err(_) => {
                    eprintln!("Не найден span с артикулом");
                    0
                }
            };
        }
        let brand = match driver.find(By::ClassName("product-summary__value")).await {
            Ok(element) => {
                element.text().await.unwrap_or_else(|_| "-".to_string())
            }
            Err(_) => "-".to_string(),
        };
        let breadcrumbs = driver.find(By::ClassName("breadcrumbs-wrapper")).await?.find_all(By::ClassName("breadcrumb")).await?;
        let category_1 = breadcrumbs[1].find(By::ClassName("breadcrumb--link")).await?.text().await?;
        let category_2 = breadcrumbs[2].find(By::ClassName("breadcrumb--link")).await?.text().await?;
        let category_3 = breadcrumbs[3].find(By::ClassName("breadcrumb--link")).await?.text().await?;

        let payment_tabs = driver.find_all(By::ClassName("h-offers-payment-tab")).await?;
        let val1 = "Картой".to_string();
        let val2 = "В рассрочку".to_string();
        let val3 = "В кредит".to_string();
        for tab in &payment_tabs {
            match tab.find(By::ClassName("h-offers-payment-tab__title")).await?.text().await? {
                val1 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000));
                    }
                    let mut offers = driver.find_all(By::ClassName("h-offer-card")).await?;
                    while offers == [] {
                        offers = driver.find_all(By::ClassName("h-offer-card")).await?;
                    }
                    let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                    let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                    let discount_on_card = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                        Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                        Err(_) => "-".to_string(),
                    };
                    let bonuses = match offers[0].find(By::ClassName("h-offer-card__bonuses")).await {
                        Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                        Err(_) => "-".to_string(),
                    };
                    let count = offers.len();
                    let rating: f64 = match driver.find(By::ClassName("product-summary__rating-average")).await {
                        Ok(element) => element.text().await?.parse().unwrap(),
                        Err(_) => 0.0,
                    };
                    let reviews_count = match driver.find(By::ClassName("product-summary__rating-reviews")).await {
                        Ok(element) => element.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap(),
                        Err(_) => 0,
                    };
                    let mut data_last_review = "-".to_string();
                    if reviews_count > 0 {
                        if let Ok(description_box) = driver.find(By::ClassName("description-card")).await {
                            if let Ok(characteristics_row) = description_box.find(By::ClassName("h-chips-stack__row")).await {
                                let buttons = characteristics_row
                                    .find_all(By::ClassName("h-chip.h-chip--desktop"))
                                    .await?;

                                for button in buttons {
                                    if button.find(By::ClassName("h-chip__text")).await?.text().await? == "Отзывы".to_string() {
                                        button.click().await?;
                                        sleep(Duration::from_millis(2000));
                                        break;
                                    }
                                }
                            }
                        }
                        let date = driver.find_all(By::ClassName("review-wrapper__rating-wrapper__date")).await?[0].text().await?;
                        let clean = date.trim().replace(" г.", "");
                        
                        let parts: Vec<&str> = clean.split_whitespace().collect();
                        if parts.len() != 3 {
                            data_last_review = "-".to_string();
                        } else {
                            let day: u32 = parts[0].parse::<u32>().unwrap();
                            let year: u32 = parts[2].parse::<u32>().unwrap();

                            let month = match parts[1] {
                                "января" => 1,
                                "февраля" => 2,
                                "марта" => 3,
                                "апреля" => 4,
                                "мая" => 5,
                                "июня" => 6,
                                "июля" => 7,
                                "августа" => 8,
                                "сентября" => 9,
                                "октября" => 10,
                                "ноября" => 11,
                                "декабря" => 12,
                                _ => 0,
                            };
                            data_last_review = format!("{}.{}.{}", day, month, year);
                        }
                    }

                    if let Ok(description_box) = driver.find(By::ClassName("description-card")).await {
                        if let Ok(characteristics_row) = description_box.find(By::ClassName("h-chips-stack__row")).await {
                            let buttons = characteristics_row
                                .find_all(By::ClassName("h-chip.h-chip--desktop"))
                                .await?;

                            let mut is_clicked = false;

                            for button in buttons {
                                if button.find(By::ClassName("h-chip__text")).await?.text().await? == "Характеристики".to_string() {
                                    button.click().await?;
                                    sleep(Duration::from_millis(2000));
                                    is_clicked = true;
                                    break;
                                }
                            }

                            if is_clicked {
                                let information_box = driver
                                    .find(By::ClassName("specs-wrapper__specs"))
                                    .await?;
                        
                                let informations = information_box
                                    .find_all(By::ClassName("product-summary"))
                                    .await?;
                        
                                let mut characteristics_all = String::new();
                        
                                for information in informations {
                                    let mut characteristics = String::new();
                                    let title = information
                                        .find(By::ClassName("product-summary__title"))
                                        .await?
                                        .text()
                                        .await?;
                                    characteristics = format!("{}{}:", characteristics, title);
                        
                                    let li_data = information
                                        .find_all(By::ClassName("product-summary__item"))
                                        .await?;
                        
                                    for data in li_data {
                                        let characteristics_name = data
                                            .find(By::ClassName("product-summary__name"))
                                            .await?;
                        
                                        let inner_span = characteristics_name.find(By::Tag("span")).await?;
                                        let name = inner_span.text().await?;
                                        let text = data
                                            .find(By::ClassName("product-summary__value"))
                                            .await?
                                            .text()
                                            .await?;
                                        characteristics = format!("{}{}:{};", characteristics, name, text);
                                    }
                        
                                    characteristics_all.push_str(&characteristics);
                                }
                                product.stats.characteristics = characteristics_all;
                            }
                        }
                    }

                    product.stats.seller_card = seller;
                    product.stats.price_card = min_price;
                    product.stats.discount_on_card = discount_on_card;
                    product.stats.bonuses = bonuses;
                    product.stats.number_of_sallers_card = count as u64;
                    product.stats.rating = rating;
                    product.stats.number_of_reviews = reviews_count;
                    product.stats.data_last_review = data_last_review; //TODO: Подправить момент,
                                                                       //что на странице сначала
                                                                       //одна дата, а потом другая.

                    let button = driver.find(By::Css("button[class='h-chip']")).await?;
                    button.click().await?;
                    sleep(Duration::from_millis(2000));

                    let mut offers = driver.find_all(By::ClassName("h-offer-card")).await?;

                    if offers.len() != 0 {
                        let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                        let discount_on_card = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let bonuses = match offers[0].find(By::ClassName("h-offer-card__bonuses")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let count = offers.len();

                        product.stats.official_partner_card = seller;
                        product.stats.official_partner_price = min_price;
                        product.stats.official_partner_discount = discount_on_card;
                        product.stats.official_partner_bonuses = bonuses;
                        product.stats.number_of_official_sallers = count as u64;
                    }

                    button.click().await?;
                    sleep(Duration::from_millis(1000));
                },
                val2 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000)); //TODO: убрать ожидание в 10 сек и
                                                             //сделать его через ожидание полей или
                                                             //просто js ответа, если возможно
                        println!("AAA");
                    }
                    println!("AAA");
                    let period_pays = driver.find_all(By::ClassName("h-chip")).await?;
                    println!("period days len: {}", period_pays.len());
                    for period in period_pays {
                        if !PERIODS.contains(&period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str()) {
                            println!("period: {}", period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str());
                            continue;
                        }
                        period.click().await?;
                        let window = driver.find(By::ClassName("h-offers__list")).await?;
                        let offers = window.find_all(By::ClassName("h-offer-card")).await?;
                        println!("offers len: {}", offers.len());
                        let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                        let discount = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let count = offers.len();

                        match period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str() {
                            "3 мес" => {
                                product.stats.price_installments_3 = min_price;
                                product.stats.seller_installments_3 = seller;
                                product.stats.discount_on_installments_3 = discount;
                                product.stats.number_of_sallers_installments_3 = count as u64;
                            },
                            "6 мес" => {
                                product.stats.price_installments_6 = min_price;
                                product.stats.seller_installments_6 = seller;
                                product.stats.discount_on_installments_6 = discount;
                                product.stats.number_of_sallers_installments_6 = count as u64;
                            },
                            "12 мес" => {
                                product.stats.price_installments_12 = min_price;
                                product.stats.seller_installments_12 = seller;
                                product.stats.discount_on_installments_12 = discount;
                                product.stats.number_of_sallers_installments_12 = count as u64;
                            },
                            "24 мес" => {
                                product.stats.price_installments_24 = min_price;
                                product.stats.seller_installments_24 = seller;
                                product.stats.discount_on_installments_24 = discount;
                                product.stats.number_of_sallers_installments_24 = count as u64;
                            },
                            &_ => panic!("WTF"),
                        }
                    }
                },
                val3 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000));
                        println!("AAA");
                    }
                    println!("AAA");
                    let period_pays = driver.find_all(By::ClassName("h-chip")).await?;
                    println!("period days len: {}", period_pays.len()); //TODO: проверить проходку
                                                                        //по периодам
                    period_pays[0].click().await?;
                    let mut seller = driver.find(By::ClassName("h-offers__list")).await?.find_all(By::ClassName("h-offer-card")).await?[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                    let mut min_price: u64 = driver.find(By::ClassName("h-offers__list")).await?.find_all(By::ClassName("h-offer-card")).await?[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap();
                    let mut count = 0;
                    for period in period_pays {
                        period.click().await?;
                        let window = driver.find(By::ClassName("h-offers__list")).await?;
                        let offers = window.find_all(By::ClassName("h-offer-card")).await?;
                        println!("offers len: {}", offers.len());
                        let new_seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let last_price = min_price.clone();
                        min_price = std::cmp::min(min_price, offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap());
                        if min_price != last_price {
                            seller = new_seller;
                            count = offers.len();
                        }
                    }
                    product.stats.seller_credit = seller;
                    product.stats.price_credit = min_price;
                    product.stats.number_of_sallers_credit = count as u64;
                },
            }
        }

        product.stats.sku = sku;
        product.stats.brand = brand;
        product.stats.category_1 = category_1;
        product.stats.category_2 = category_2;
        product.stats.category_3 = category_3;
    }

    println!("products: {:#?}", products);

    Ok(())
}


#[derive(Debug, Clone)]
struct Product {
    name: String,
    cost: f64,
    url: String,
    stats: ProductStats,
}


#[derive(Debug, Clone)]
struct ProductStats {
    sku: u64,
    brand: String,
    category_1: String,
    category_2: String,
    category_3: String,
    category_4: String,
    category_5: String,
    seller_card: String,
    seller_installments_3: String,
    seller_installments_6: String,
    seller_installments_12: String,
    seller_installments_24: String,
    seller_credit: String,
    price_card: String,
    price_installments_3: String,
    price_installments_6: String,
    price_installments_12: String,
    price_installments_24: String,
    price_credit: u64,
    official_partner_card: String,
    official_partner_price: String,
    official_partner_bonuses: String,
    official_partner_discount: String,
    bonuses: String,
    discount_on_card: String,
    discount_on_installments_3: String,
    discount_on_installments_6: String,
    discount_on_installments_12: String,
    discount_on_installments_24: String,
    number_of_sales: u64,
    turnover: u64,
    number_of_sallers_card: u64,
    number_of_official_sallers: u64,
    number_of_sallers_installments_3: u64,
    number_of_sallers_installments_6: u64,
    number_of_sallers_installments_12: u64,
    number_of_sallers_installments_24: u64,
    number_of_sallers_credit: u64,
    rating: f64,
    number_of_reviews: u64,
    data_last_review: String,
    characteristics: String,
}


impl ProductStats {
    fn new() -> ProductStats {
        ProductStats {
            sku: 0,
            brand: "-".to_string(),
            category_1: "-".to_string(),
            category_2: "-".to_string(),
            category_3: "-".to_string(),
            category_4: "-".to_string(),
            category_5: "-".to_string(),
            seller_card: "-".to_string(),
            seller_installments_3: "-".to_string(),
            seller_installments_6: "-".to_string(),
            seller_installments_12: "-".to_string(),
            seller_installments_24: "-".to_string(),
            seller_credit: "-".to_string(),
            price_card: "-".to_string(),
            price_installments_3: "-".to_string(),
            price_installments_6: "-".to_string(),
            price_installments_12: "-".to_string(),
            price_installments_24: "-".to_string(),
            price_credit: 0,
            official_partner_card: "-".to_string(),
            official_partner_price: "-".to_string(),
            official_partner_bonuses: "-".to_string(),
            official_partner_discount: "-".to_string(),
            bonuses: "-".to_string(),
            discount_on_card: "-".to_string(),
            discount_on_installments_3: "-".to_string(),
            discount_on_installments_6: "-".to_string(),
            discount_on_installments_12: "-".to_string(),
            discount_on_installments_24: "-".to_string(),
            number_of_sales: 0,
            turnover: 0,
            number_of_sallers_card: 0,
            number_of_official_sallers: 0,
            number_of_sallers_installments_3: 0,
            number_of_sallers_installments_6: 0,
            number_of_sallers_installments_12: 0,
            number_of_sallers_installments_24: 0,
            number_of_sallers_credit: 0,
            rating: 0.0,
            number_of_reviews: 0,
            data_last_review: "-".to_string(),
            characteristics: "-".to_string(),
        }
    }
}


#[derive(Debug, Clone)]
struct ProductJewelry {
    name: String,
    cost: f64,
    url: String,
    stats: ProductJewelryStats,
}


#[derive(Debug, Clone)]
struct ProductJewelryStats {
    sku: u64,
    brand: String,
    category_1: String,
    category_2: String,
    category_3: String,
    category_4: String,
    category_5: String,
    seller_card: String,
    seller_installments_3: String,
    seller_installments_6: String,
    seller_installments_12: String,
    seller_installments_24: String,
    seller_credit: String,
    price_card: String,
    price_installments_3: String,
    price_installments_6: String,
    price_installments_12: String,
    price_installments_24: String,
    price_credit: u64,
    official_partner_card: String,
    official_partner_price: String,
    official_partner_bonuses: String,
    official_partner_discount: String,
    bonuses: String,
    discount_on_card: String,
    discount_on_installments_3: String,
    discount_on_installments_6: String,
    discount_on_installments_12: String,
    discount_on_installments_24: String,
    number_of_sales: u64,
    turnover: u64,
    number_of_sallers_card: u64,
    number_of_official_sallers: u64,
    number_of_sallers_installments_3: u64,
    number_of_sallers_installments_6: u64,
    number_of_sallers_installments_12: u64,
    number_of_sallers_installments_24: u64,
    number_of_sallers_credit: u64,
    rating: f64,
    number_of_reviews: u64,
    data_last_review: String,
    sample: u64,
    metal_color: String,
    material: String,
    insert: String,
    country: String,
    lenght: String,
    size: String,
    weight_in_title: f64,
    weight_in_description: String,
    for_whom: String,
    characteristics: String,
}


impl ProductJewelryStats {
    fn new() -> ProductJewelryStats {
        ProductJewelryStats {
            sku: 0,
            brand: "-".to_string(),
            category_1: "-".to_string(),
            category_2: "-".to_string(),
            category_3: "-".to_string(),
            category_4: "-".to_string(),
            category_5: "-".to_string(),
            seller_card: "-".to_string(),
            seller_installments_3: "-".to_string(),
            seller_installments_6: "-".to_string(),
            seller_installments_12: "-".to_string(),
            seller_installments_24: "-".to_string(),
            seller_credit: "-".to_string(),
            price_card: "-".to_string(),
            price_installments_3: "-".to_string(),
            price_installments_6: "-".to_string(),
            price_installments_12: "-".to_string(),
            price_installments_24: "-".to_string(),
            price_credit: 0,
            official_partner_card: "-".to_string(),
            official_partner_price: "-".to_string(),
            official_partner_bonuses: "-".to_string(),
            official_partner_discount: "-".to_string(),
            bonuses: "-".to_string(),
            discount_on_card: "-".to_string(),
            discount_on_installments_3: "-".to_string(),
            discount_on_installments_6: "-".to_string(),
            discount_on_installments_12: "-".to_string(),
            discount_on_installments_24: "-".to_string(),
            number_of_sales: 0,
            turnover: 0,
            number_of_sallers_card: 0,
            number_of_official_sallers: 0,
            number_of_sallers_installments_3: 0,
            number_of_sallers_installments_6: 0,
            number_of_sallers_installments_12: 0,
            number_of_sallers_installments_24: 0,
            number_of_sallers_credit: 0,
            rating: 0.0,
            number_of_reviews: 0,
            data_last_review: "-".to_string(),
            sample: 0,
            metal_color: "-".to_string(),
            material: "-".to_string(),
            insert: "-".to_string(),
            country: "-".to_string(),
            lenght: "-".to_string(),
            size: "-".to_string(),
            weight_in_title: 0.0,
            weight_in_description: "-".to_string(),
            for_whom: "-".to_string(),
            characteristics: "-".to_string(),
        }
    }
}


async fn process_jewelry_products_promotion(driver: &WebDriver, url: &str) -> Result<(), CastomError> {
    driver.goto(url).await?;
    sleep(Duration::from_millis(10000));

    match driver.find(By::ClassName("filter-IS_SPECIAL_OFFER")).await {
        Ok(element) => {
            element.find(By::ClassName("switch")).await?.click().await?;
            sleep(Duration::from_millis(2000));
        }
        Err(_) => {},
    }

    let amount = driver.find(By::ClassName("category-page-title__amount-inline")).await?.text().await?;
    let mut cards = driver.find_all(By::Css(".h-product-card.category-page-product")).await?;
  
    let amount = amount.replace(" ", "");

    let ind_raw = amount.find("т");

    let ind = match ind_raw {
        Some(value) => value,
        None => {
            eprintln!("error getting amount in: {url}");
            amount.len()
        }
    };

    let amount: usize = amount[..ind].parse().unwrap();

    println!("amount: {amount}");
    sleep(Duration::from_millis(2000));

    while cards.len() != amount {
        println!("cards len: {}", cards.len());
        let last = cards.last().unwrap();
        last.scroll_into_view().await?;
    
        cards = driver.find_all(By::Css(".h-product-card.category-page-product")).await?;
    }

    println!("cards len: {}", cards.len());

    let mut products: Vec<ProductJewelry> = Vec::new();

    for card in cards {
        let name: String = card.find(By::ClassName("h-product-card__title")).await?.text().await?;

        let lower = name.to_lowercase();

        let re = Regex::new(r"(?i)(\d+(?:[.,]\d+)?)\s*г").unwrap();
   
        let mut weight_in_title = 0.0;

        for cap in re.captures_iter(&name) {
            let num_str = &cap[1];
            let normalized = num_str.replace(",", ".");
            if let Ok(weight) = normalized.parse::<f64>() {
                weight_in_title = weight;
            }
        }
        
        if let Some(caps) = Regex::new(r"вес\s*(\d+(?:[.,]\d+)?)").unwrap().captures(&lower) {
            let num_str = &caps[1].replace(",", ".");
            if let Ok(w) = num_str.parse::<f64>() {
                weight_in_title = w;
            }
        }

        let cost: f64 = card.find(By::ClassName("h-product-card__price")).await?.text().await?.replace("₸", "").replace(" ", "").parse().unwrap();
        let url: String;
        if let Ok(Some(href)) = card.attr("href").await {
            url = href;
        } else {
            panic!("cant get href from element");
        }
        let mut stats = ProductJewelryStats::new();
        stats.weight_in_title = weight_in_title;
        products.push(ProductJewelry{
            name,
            cost,
            url,
            stats,
        });
    }

    for product in &mut products {
        let url_product = format!("https://halykmarket.kz{}", product.url);
        driver.goto(&url_product).await?;
        let article_span = driver
            .find(By::XPath(r#"//span[text()='Артикул: ']/following-sibling::span[1]"#))
            .await;

        let mut sku: u64 = match article_span {
            Ok(ref span) => {
                let text = span.text().await?;
                text.parse().unwrap()
            }
            Err(_) => {
                eprintln!("Не найден span с артикулом");
                0
            }
        };
        if sku == 0 {
            driver.goto(&url_product).await?;
            sleep(Duration::from_millis(2000));
            sku = match article_span {
                Ok(span) => {
                    let text = span.text().await?;
                    text.parse().unwrap()
                }
                Err(_) => {
                    eprintln!("Не найден span с артикулом");
                    0
                }
            };
        }
        let brand = match driver.find(By::ClassName("product-summary__value")).await {
            Ok(element) => {
                element.text().await.unwrap_or_else(|_| "-".to_string())
            }
            Err(_) => "-".to_string(),
        };
        let breadcrumbs = driver.find(By::ClassName("breadcrumbs-wrapper")).await?.find_all(By::ClassName("breadcrumb")).await?;
        let category_1 = breadcrumbs[1].find(By::ClassName("breadcrumb--link")).await?.text().await?;
        let category_2 = breadcrumbs[2].find(By::ClassName("breadcrumb--link")).await?.text().await?;
        let category_3 = breadcrumbs[3].find(By::ClassName("breadcrumb--link")).await?.text().await?;

        let payment_tabs = driver.find_all(By::ClassName("h-offers-payment-tab")).await?;
        let val1 = "Картой".to_string();
        let val2 = "В рассрочку".to_string();
        let val3 = "В кредит".to_string();
        for tab in &payment_tabs {
            match tab.find(By::ClassName("h-offers-payment-tab__title")).await?.text().await? {
                val1 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000));
                    }
                    let mut offers = driver.find_all(By::ClassName("h-offer-card")).await?;
                    while offers == [] {
                        offers = driver.find_all(By::ClassName("h-offer-card")).await?;
                    }
                    let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                    let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                    let discount_on_card = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                        Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                        Err(_) => "-".to_string(),
                    };
                    let bonuses = match offers[0].find(By::ClassName("h-offer-card__bonuses")).await {
                        Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                        Err(_) => "-".to_string(),
                    };
                    let count = offers.len();
                    let rating: f64 = match driver.find(By::ClassName("product-summary__rating-average")).await {
                        Ok(element) => element.text().await?.parse().unwrap(),
                        Err(_) => 0.0,
                    };
                    let reviews_count = match driver.find(By::ClassName("product-summary__rating-reviews")).await {
                        Ok(element) => element.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap(),
                        Err(_) => 0,
                    };
                    let mut data_last_review = "-".to_string();
                    if reviews_count > 0 {
                        if let Ok(description_box) = driver.find(By::ClassName("description-card")).await {
                            if let Ok(characteristics_row) = description_box.find(By::ClassName("h-chips-stack__row")).await {
                                let buttons = characteristics_row
                                    .find_all(By::ClassName("h-chip.h-chip--desktop"))
                                    .await?;

                                for button in buttons {
                                    if button.find(By::ClassName("h-chip__text")).await?.text().await? == "Отзывы".to_string() {
                                        button.click().await?;
                                        sleep(Duration::from_millis(2000));
                                        break;
                                    }
                                }
                            }
                        }
                        let date = driver.find_all(By::ClassName("review-wrapper__rating-wrapper__date")).await?[0].text().await?;
                        let clean = date.trim().replace(" г.", "");
                        
                        let parts: Vec<&str> = clean.split_whitespace().collect();
                        if parts.len() != 3 {
                            data_last_review = "-".to_string();
                        } else {
                            let day: u32 = parts[0].parse::<u32>().unwrap();
                            let year: u32 = parts[2].parse::<u32>().unwrap();

                            let month = match parts[1] {
                                "января" => 1,
                                "февраля" => 2,
                                "марта" => 3,
                                "апреля" => 4,
                                "мая" => 5,
                                "июня" => 6,
                                "июля" => 7,
                                "августа" => 8,
                                "сентября" => 9,
                                "октября" => 10,
                                "ноября" => 11,
                                "декабря" => 12,
                                _ => 0,
                            };
                            data_last_review = format!("{}.{}.{}", day, month, year);
                        }
                    }

                    if let Ok(description_box) = driver.find(By::ClassName("description-card")).await {
                        if let Ok(characteristics_row) = description_box.find(By::ClassName("h-chips-stack__row")).await {
                            let buttons = characteristics_row
                                .find_all(By::ClassName("h-chip.h-chip--desktop"))
                                .await?;

                            let mut is_clicked = false;

                            for button in buttons {
                                if button.find(By::ClassName("h-chip__text")).await?.text().await? == "Характеристики".to_string() {
                                    button.click().await?;
                                    sleep(Duration::from_millis(2000));
                                    is_clicked = true;
                                    break;
                                }
                            }

                            if is_clicked {
                                let information_box = driver
                                    .find(By::ClassName("specs-wrapper__specs"))
                                    .await?;
                        
                                let informations = information_box
                                    .find_all(By::ClassName("product-summary"))
                                    .await?;
                        
                                let mut characteristics_all = String::new();
                        
                                for information in informations {
                                    let mut characteristics = String::new();
                                    let title = information
                                        .find(By::ClassName("product-summary__title"))
                                        .await?
                                        .text()
                                        .await?;
                                    characteristics = format!("{}{}:", characteristics, title);
                        
                                    let li_data = information
                                        .find_all(By::ClassName("product-summary__item"))
                                        .await?;
                        
                                    for data in li_data {
                                        let characteristics_name = data
                                            .find(By::ClassName("product-summary__name"))
                                            .await?;
                        
                                        let inner_span = characteristics_name.find(By::Tag("span")).await?;
                                        let name = inner_span.text().await?;
                                        let text = data
                                            .find(By::ClassName("product-summary__value"))
                                            .await?
                                            .text()
                                            .await?;
                                        match name.as_str() {
                                            "Проба" => product.stats.sample = text.parse::<u64>().unwrap(),
                                            "Цвет металла" => product.stats.metal_color = text,
                                            "Материал" => product.stats.material = text,
                                            "Вставка" => product.stats.insert = text,
                                            "Страна производства" => product.stats.country = text,
                                            "Страна производитель" => product.stats.country = text,
                                            "Длина" => product.stats.lenght = text,
                                            "Длина изделия" => product.stats.lenght = text,
                                            "Размер" => product.stats.size = text,
                                            "Вес" => product.stats.weight_in_description = text,
                                            "Вес изделия" => product.stats.weight_in_description = text,
                                            "Для кого" => product.stats.for_whom = text,
                                            "Пол" => product.stats.for_whom = text,
                                            "Назначение" => product.stats.for_whom = text,
                                            _ => characteristics = format!("{}{}:{};", characteristics, name, text),
                                        }
                                    }
                        
                                    characteristics_all.push_str(&characteristics);
                                }
                                product.stats.characteristics = characteristics_all;
                            }
                        }
                    }

                    product.stats.seller_card = seller;
                    product.stats.price_card = min_price;
                    product.stats.discount_on_card = discount_on_card;
                    product.stats.bonuses = bonuses;
                    product.stats.number_of_sallers_card = count as u64;
                    product.stats.rating = rating;
                    product.stats.number_of_reviews = reviews_count;
                    product.stats.data_last_review = data_last_review; //TODO: Подправить момент,
                                                                       //что на странице сначала
                                                                       //одна дата, а потом другая.

                    let button = driver.find(By::Css("button[class='h-chip']")).await?;
                    button.click().await?;
                    sleep(Duration::from_millis(2000));

                    let mut offers = driver.find_all(By::ClassName("h-offer-card")).await?;

                    if offers.len() != 0 {
                        let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                        let discount_on_card = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let bonuses = match offers[0].find(By::ClassName("h-offer-card__bonuses")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let count = offers.len();

                        product.stats.official_partner_card = seller;
                        product.stats.official_partner_price = min_price;
                        product.stats.official_partner_discount = discount_on_card;
                        product.stats.official_partner_bonuses = bonuses;
                        product.stats.number_of_official_sallers = count as u64;
                    }

                    button.click().await?;
                    sleep(Duration::from_millis(1000));
                },
                val2 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000)); //TODO: убрать ожидание в 10 сек и
                                                             //сделать его через ожидание полей или
                                                             //просто js ответа, если возможно
                        println!("AAA");
                    }
                    println!("AAA");
                    let period_pays = driver.find_all(By::ClassName("h-chip")).await?;
                    println!("period days len: {}", period_pays.len());
                    for period in period_pays {
                        if !PERIODS.contains(&period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str()) {
                            println!("period: {}", period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str());
                            continue;
                        }
                        period.click().await?;
                        let window = driver.find(By::ClassName("h-offers__list")).await?;
                        let offers = window.find_all(By::ClassName("h-offer-card")).await?;
                        println!("offers len: {}", offers.len());
                        let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                        let discount = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let count = offers.len();

                        match period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str() {
                            "3 мес" => {
                                product.stats.price_installments_3 = min_price;
                                product.stats.seller_installments_3 = seller;
                                product.stats.discount_on_installments_3 = discount;
                                product.stats.number_of_sallers_installments_3 = count as u64;
                            },
                            "6 мес" => {
                                product.stats.price_installments_6 = min_price;
                                product.stats.seller_installments_6 = seller;
                                product.stats.discount_on_installments_6 = discount;
                                product.stats.number_of_sallers_installments_6 = count as u64;
                            },
                            "12 мес" => {
                                product.stats.price_installments_12 = min_price;
                                product.stats.seller_installments_12 = seller;
                                product.stats.discount_on_installments_12 = discount;
                                product.stats.number_of_sallers_installments_12 = count as u64;
                            },
                            "24 мес" => {
                                product.stats.price_installments_24 = min_price;
                                product.stats.seller_installments_24 = seller;
                                product.stats.discount_on_installments_24 = discount;
                                product.stats.number_of_sallers_installments_24 = count as u64;
                            },
                            &_ => panic!("WTF"),
                        }
                    }
                },
                val3 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000));
                        println!("AAA");
                    }
                    println!("AAA");
                    let period_pays = driver.find_all(By::ClassName("h-chip")).await?;
                    println!("period days len: {}", period_pays.len()); //TODO: проверить проходку
                                                                        //по периодам
                    period_pays[0].click().await?;
                    let mut seller = driver.find(By::ClassName("h-offers__list")).await?.find_all(By::ClassName("h-offer-card")).await?[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                    let mut min_price: u64 = driver.find(By::ClassName("h-offers__list")).await?.find_all(By::ClassName("h-offer-card")).await?[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap();
                    let mut count = 0;
                    for period in period_pays {
                        period.click().await?;
                        let window = driver.find(By::ClassName("h-offers__list")).await?;
                        let offers = window.find_all(By::ClassName("h-offer-card")).await?;
                        println!("offers len: {}", offers.len());
                        let new_seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let last_price = min_price.clone();
                        min_price = std::cmp::min(min_price, offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap());
                        if min_price != last_price {
                            seller = new_seller;
                            count = offers.len();
                        }
                    }
                    product.stats.seller_credit = seller;
                    product.stats.price_credit = min_price;
                    product.stats.number_of_sallers_credit = count as u64;
                },
            }
        }

        product.stats.sku = sku;
        product.stats.brand = brand;
        product.stats.category_1 = category_1;
        product.stats.category_2 = category_2;
        product.stats.category_3 = category_3;
    }

    println!("products: {:#?}", products);

    Ok(())
}

async fn process_jewelry_products(driver: &WebDriver, url: &str) -> Result<(), CastomError> {
    driver.goto(url).await?;
    sleep(Duration::from_millis(10000));

    let amount = driver.find(By::ClassName("category-page-title__amount-inline")).await?.text().await?;
    let mut cards = driver.find_all(By::Css(".h-product-card.category-page-product")).await?;
  
    let amount = amount.replace(" ", "");

    let ind_raw = amount.find("т");

    let ind = match ind_raw {
        Some(value) => value,
        None => {
            eprintln!("error getting amount in: {url}");
            amount.len()
        }
    };

    let amount: usize = amount[..ind].parse().unwrap();

    println!("amount: {amount}");
    sleep(Duration::from_millis(2000));

    while cards.len() != amount {
        println!("cards len: {}", cards.len());
        let last = cards.last().unwrap();
        last.scroll_into_view().await?;
    
        cards = driver.find_all(By::Css(".h-product-card.category-page-product")).await?;
    }

    println!("cards len: {}", cards.len());

    let mut products: Vec<ProductJewelry> = Vec::new();

    for card in cards {
        let name: String = card.find(By::ClassName("h-product-card__title")).await?.text().await?;

        let lower = name.to_lowercase();

        let re = Regex::new(r"(?i)(\d+(?:[.,]\d+)?)\s*г").unwrap();
   
        let mut weight_in_title = 0.0;

        for cap in re.captures_iter(&name) {
            let num_str = &cap[1];
            let normalized = num_str.replace(",", ".");
            if let Ok(weight) = normalized.parse::<f64>() {
                weight_in_title = weight;
            }
        }
        
        if let Some(caps) = Regex::new(r"вес\s*(\d+(?:[.,]\d+)?)").unwrap().captures(&lower) {
            let num_str = &caps[1].replace(",", ".");
            if let Ok(w) = num_str.parse::<f64>() {
                weight_in_title = w;
            }
        }

        let cost: f64 = card.find(By::ClassName("h-product-card__price")).await?.text().await?.replace("₸", "").replace(" ", "").parse().unwrap();
        let url: String;
        if let Ok(Some(href)) = card.attr("href").await {
            url = href;
        } else {
            panic!("cant get href from element");
        }
        let mut stats = ProductJewelryStats::new();
        stats.weight_in_title = weight_in_title;
        products.push(ProductJewelry{
            name,
            cost,
            url,
            stats,
        });
    }

    for product in &mut products {
        let url_product = format!("https://halykmarket.kz{}", product.url);
        driver.goto(&url_product).await?;
        let article_span = driver
            .find(By::XPath(r#"//span[text()='Артикул: ']/following-sibling::span[1]"#))
            .await;

        let mut sku: u64 = match article_span {
            Ok(ref span) => {
                let text = span.text().await?;
                text.parse().unwrap()
            }
            Err(_) => {
                eprintln!("Не найден span с артикулом");
                0
            }
        };
        if sku == 0 {
            driver.goto(&url_product).await?;
            sleep(Duration::from_millis(2000));
            sku = match article_span {
                Ok(span) => {
                    let text = span.text().await?;
                    text.parse().unwrap()
                }
                Err(_) => {
                    eprintln!("Не найден span с артикулом");
                    0
                }
            };
        }
        let brand = match driver.find(By::ClassName("product-summary__value")).await {
            Ok(element) => {
                element.text().await.unwrap_or_else(|_| "-".to_string())
            }
            Err(_) => "-".to_string(),
        };
        let breadcrumbs = driver.find(By::ClassName("breadcrumbs-wrapper")).await?.find_all(By::ClassName("breadcrumb")).await?;
        let category_1 = breadcrumbs[1].find(By::ClassName("breadcrumb--link")).await?.text().await?;
        let category_2 = breadcrumbs[2].find(By::ClassName("breadcrumb--link")).await?.text().await?;
        let category_3 = breadcrumbs[3].find(By::ClassName("breadcrumb--link")).await?.text().await?;

        let payment_tabs = driver.find_all(By::ClassName("h-offers-payment-tab")).await?;
        let val1 = "Картой".to_string();
        let val2 = "В рассрочку".to_string();
        let val3 = "В кредит".to_string();
        for tab in &payment_tabs {
            match tab.find(By::ClassName("h-offers-payment-tab__title")).await?.text().await? {
                val1 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000));
                    }
                    let mut offers = driver.find_all(By::ClassName("h-offer-card")).await?;
                    while offers == [] {
                        offers = driver.find_all(By::ClassName("h-offer-card")).await?;
                    }
                    let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                    let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                    let discount_on_card = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                        Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                        Err(_) => "-".to_string(),
                    };
                    let bonuses = match offers[0].find(By::ClassName("h-offer-card__bonuses")).await {
                        Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                        Err(_) => "-".to_string(),
                    };
                    let count = offers.len();
                    let rating: f64 = match driver.find(By::ClassName("product-summary__rating-average")).await {
                        Ok(element) => element.text().await?.parse().unwrap(),
                        Err(_) => 0.0,
                    };
                    let reviews_count = match driver.find(By::ClassName("product-summary__rating-reviews")).await {
                        Ok(element) => element.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap(),
                        Err(_) => 0,
                    };
                    let mut data_last_review = "-".to_string();
                    if reviews_count > 0 {
                        if let Ok(description_box) = driver.find(By::ClassName("description-card")).await {
                            if let Ok(characteristics_row) = description_box.find(By::ClassName("h-chips-stack__row")).await {
                                let buttons = characteristics_row
                                    .find_all(By::ClassName("h-chip.h-chip--desktop"))
                                    .await?;

                                for button in buttons {
                                    if button.find(By::ClassName("h-chip__text")).await?.text().await? == "Отзывы".to_string() {
                                        button.click().await?;
                                        sleep(Duration::from_millis(2000));
                                        break;
                                    }
                                }
                            }
                        }
                        let date = driver.find_all(By::ClassName("review-wrapper__rating-wrapper__date")).await?[0].text().await?;
                        let clean = date.trim().replace(" г.", "");
                        
                        let parts: Vec<&str> = clean.split_whitespace().collect();
                        if parts.len() != 3 {
                            data_last_review = "-".to_string();
                        } else {
                            let day: u32 = parts[0].parse::<u32>().unwrap();
                            let year: u32 = parts[2].parse::<u32>().unwrap();

                            let month = match parts[1] {
                                "января" => 1,
                                "февраля" => 2,
                                "марта" => 3,
                                "апреля" => 4,
                                "мая" => 5,
                                "июня" => 6,
                                "июля" => 7,
                                "августа" => 8,
                                "сентября" => 9,
                                "октября" => 10,
                                "ноября" => 11,
                                "декабря" => 12,
                                _ => 0,
                            };
                            data_last_review = format!("{}.{}.{}", day, month, year);
                        }
                    }

                    if let Ok(description_box) = driver.find(By::ClassName("description-card")).await {
                        if let Ok(characteristics_row) = description_box.find(By::ClassName("h-chips-stack__row")).await {
                            let buttons = characteristics_row
                                .find_all(By::ClassName("h-chip.h-chip--desktop"))
                                .await?;

                            let mut is_clicked = false;

                            for button in buttons {
                                if button.find(By::ClassName("h-chip__text")).await?.text().await? == "Характеристики".to_string() {
                                    button.click().await?;
                                    sleep(Duration::from_millis(2000));
                                    is_clicked = true;
                                    break;
                                }
                            }

                            if is_clicked {
                                let information_box = driver
                                    .find(By::ClassName("specs-wrapper__specs"))
                                    .await?;
                        
                                let informations = information_box
                                    .find_all(By::ClassName("product-summary"))
                                    .await?;
                        
                                let mut characteristics_all = String::new();
                        
                                for information in informations {
                                    let mut characteristics = String::new();
                                    let title = information
                                        .find(By::ClassName("product-summary__title"))
                                        .await?
                                        .text()
                                        .await?;
                                    characteristics = format!("{}{}:", characteristics, title);
                        
                                    let li_data = information
                                        .find_all(By::ClassName("product-summary__item"))
                                        .await?;
                        
                                    for data in li_data {
                                        let characteristics_name = data
                                            .find(By::ClassName("product-summary__name"))
                                            .await?;
                        
                                        let inner_span = characteristics_name.find(By::Tag("span")).await?;
                                        let name = inner_span.text().await?;
                                        let text = data
                                            .find(By::ClassName("product-summary__value"))
                                            .await?
                                            .text()
                                            .await?;
                                        match name.as_str() {
                                            "Проба" => product.stats.sample = text.parse::<u64>().unwrap(),
                                            "Цвет металла" => product.stats.metal_color = text,
                                            "Материал" => product.stats.material = text,
                                            "Вставка" => product.stats.insert = text,
                                            "Страна производства" => product.stats.country = text,
                                            "Страна производитель" => product.stats.country = text,
                                            "Длина" => product.stats.lenght = text,
                                            "Длина изделия" => product.stats.lenght = text,
                                            "Размер" => product.stats.size = text,
                                            "Вес" => product.stats.weight_in_description = text,
                                            "Вес изделия" => product.stats.weight_in_description = text,
                                            "Для кого" => product.stats.for_whom = text,
                                            "Пол" => product.stats.for_whom = text,
                                            "Назначение" => product.stats.for_whom = text,
                                            _ => characteristics = format!("{}{}:{};", characteristics, name, text),
                                        }
                                    }
                        
                                    characteristics_all.push_str(&characteristics);
                                }
                                product.stats.characteristics = characteristics_all;
                            }
                        }
                    }

                    product.stats.seller_card = seller;
                    product.stats.price_card = min_price;
                    product.stats.discount_on_card = discount_on_card;
                    product.stats.bonuses = bonuses;
                    product.stats.number_of_sallers_card = count as u64;
                    product.stats.rating = rating;
                    product.stats.number_of_reviews = reviews_count;
                    product.stats.data_last_review = data_last_review; //TODO: Подправить момент,
                                                                       //что на странице сначала
                                                                       //одна дата, а потом другая.

                    let button = driver.find(By::Css("button[class='h-chip']")).await?;
                    button.click().await?;
                    sleep(Duration::from_millis(2000));

                    let mut offers = driver.find_all(By::ClassName("h-offer-card")).await?;

                    if offers.len() != 0 {
                        let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                        let discount_on_card = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let bonuses = match offers[0].find(By::ClassName("h-offer-card__bonuses")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let count = offers.len();

                        product.stats.official_partner_card = seller;
                        product.stats.official_partner_price = min_price;
                        product.stats.official_partner_discount = discount_on_card;
                        product.stats.official_partner_bonuses = bonuses;
                        product.stats.number_of_official_sallers = count as u64;
                    }

                    button.click().await?;
                    sleep(Duration::from_millis(1000));
                },
                val2 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000)); //TODO: убрать ожидание в 10 сек и
                                                             //сделать его через ожидание полей или
                                                             //просто js ответа, если возможно
                        println!("AAA");
                    }
                    println!("AAA");
                    let period_pays = driver.find_all(By::ClassName("h-chip")).await?;
                    println!("period days len: {}", period_pays.len());
                    for period in period_pays {
                        if !PERIODS.contains(&period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str()) {
                            println!("period: {}", period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str());
                            continue;
                        }
                        period.click().await?;
                        let window = driver.find(By::ClassName("h-offers__list")).await?;
                        let offers = window.find_all(By::ClassName("h-offer-card")).await?;
                        println!("offers len: {}", offers.len());
                        let seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let min_price = offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?;
                        let discount = match offers[0].find(By::ClassName("h-offer-card__discount")).await {
                            Ok(element) => element.text().await.unwrap_or_else(|_| "-".to_string()),
                            Err(_) => "-".to_string(),
                        };
                        let count = offers.len();

                        match period.find(By::ClassName("h-chip__text")).await?.text().await?.as_str() {
                            "3 мес" => {
                                product.stats.price_installments_3 = min_price;
                                product.stats.seller_installments_3 = seller;
                                product.stats.discount_on_installments_3 = discount;
                                product.stats.number_of_sallers_installments_3 = count as u64;
                            },
                            "6 мес" => {
                                product.stats.price_installments_6 = min_price;
                                product.stats.seller_installments_6 = seller;
                                product.stats.discount_on_installments_6 = discount;
                                product.stats.number_of_sallers_installments_6 = count as u64;
                            },
                            "12 мес" => {
                                product.stats.price_installments_12 = min_price;
                                product.stats.seller_installments_12 = seller;
                                product.stats.discount_on_installments_12 = discount;
                                product.stats.number_of_sallers_installments_12 = count as u64;
                            },
                            "24 мес" => {
                                product.stats.price_installments_24 = min_price;
                                product.stats.seller_installments_24 = seller;
                                product.stats.discount_on_installments_24 = discount;
                                product.stats.number_of_sallers_installments_24 = count as u64;
                            },
                            &_ => panic!("WTF"),
                        }
                    }
                },
                val3 => {
                    if payment_tabs.len() != 1 {
                        tab.click().await?;
                        println!("Клик по вкладке выполнен");
                        sleep(Duration::from_millis(10000));
                        println!("AAA");
                    }
                    println!("AAA");
                    let period_pays = driver.find_all(By::ClassName("h-chip")).await?;
                    println!("period days len: {}", period_pays.len()); //TODO: проверить проходку
                                                                        //по периодам
                    period_pays[0].click().await?;
                    let mut seller = driver.find(By::ClassName("h-offers__list")).await?.find_all(By::ClassName("h-offer-card")).await?[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                    let mut min_price: u64 = driver.find(By::ClassName("h-offers__list")).await?.find_all(By::ClassName("h-offer-card")).await?[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap();
                    let mut count = 0;
                    for period in period_pays {
                        period.click().await?;
                        let window = driver.find(By::ClassName("h-offers__list")).await?;
                        let offers = window.find_all(By::ClassName("h-offer-card")).await?;
                        println!("offers len: {}", offers.len());
                        let new_seller = offers[0].find(By::ClassName("h-offer-card__merchant-link")).await?.text().await?;
                        let last_price = min_price.clone();
                        min_price = std::cmp::min(min_price, offers[0].find(By::ClassName("h-offer-card__new-price")).await?.text().await?.as_str().chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().replace(' ', ""). parse().unwrap());
                        if min_price != last_price {
                            seller = new_seller;
                            count = offers.len();
                        }
                    }
                    product.stats.seller_credit = seller;
                    product.stats.price_credit = min_price;
                    product.stats.number_of_sallers_credit = count as u64;
                },
            }
        }

        product.stats.sku = sku;
        product.stats.brand = brand;
        product.stats.category_1 = category_1;
        product.stats.category_2 = category_2;
        product.stats.category_3 = category_3;
    }

    println!("products: {:#?}", products);

    Ok(())
}


#[tokio::main]
async fn main() -> Result<(), CastomError> {
    let cities: Vec<&str> = [
        "https://halykmarket.kz/",
        "https://halykmarket.kz/astana",
        "hhttps://halykmarket.kz/karaganda",
        "hhttps://halykmarket.kz/shymkent",
        "hhttps://halykmarket.kz/shu",
        "hhttps://halykmarket.kz/shardara",
        "hhttps://halykmarket.kz/tekeli",
        "hhttps://halykmarket.kz/stepnogorsk",
        "hhttps://halykmarket.kz/lisakovsk",
        "hhttps://halykmarket.kz/kentau",
        "hhttps://halykmarket.kz/karatau",
        "hhttps://halykmarket.kz/zharkent",
        "hhttps://halykmarket.kz/beineu",
        "hhttps://halykmarket.kz/baykonyr",
        "hhttps://halykmarket.kz/aralsk",
        "hhttps://halykmarket.kz/aksu",
        "hhttps://halykmarket.kz/balkhash",
        "hhttps://halykmarket.kz/zhetysay",
        "hhttps://halykmarket.kz/aksay",
        "hhttps://halykmarket.kz/shieli",
        "hhttps://halykmarket.kz/saryagash",
        "hhttps://halykmarket.kz/zhanaozen",
        "hhttps://halykmarket.kz/turkestan",
        "hhttps://halykmarket.kz/esik",
        "hhttps://halykmarket.kz/temirtau",
        "hhttps://halykmarket.kz/korday",
        "hhttps://halykmarket.kz/konaev",
        "hhttps://halykmarket.kz/kaskelen",
        "hhttps://halykmarket.kz/zhezkazgan",
        "hhttps://halykmarket.kz/ekibastuz",
        "hhttps://halykmarket.kz/uralsk",
        "hhttps://halykmarket.kz/taraz",
        "hhttps://halykmarket.kz/taldykorgan",
        "hhttps://halykmarket.kz/semey",
        "hhttps://halykmarket.kz/petropavlovsk",
        "hhttps://halykmarket.kz/kyzylorda",
        "hhttps://halykmarket.kz/kostanay",
        "hhttps://halykmarket.kz/kokshetau",
        "hhttps://halykmarket.kz/atyrau",
        "hhttps://halykmarket.kz/aktau",
        "hhttps://halykmarket.kz/ust-kamenogorsk",
        "hhttps://halykmarket.kz/pavlodar",
        "hhttps://halykmarket.kz/aktobe",
        "hhttps://halykmarket.kz/arys",
        "hhttps://halykmarket.kz/altay",
        "hhttps://halykmarket.kz/saran",
        "hhttps://halykmarket.kz/alga",
        "hhttps://halykmarket.kz/arkalyk",
        "hhttps://halykmarket.kz/zhanaarka",
        "hhttps://halykmarket.kz/atbasar",
        "hhttps://halykmarket.kz/ayagoz",
        "hhttps://halykmarket.kz/yereimentau",
        "hhttps://halykmarket.kz/zhalagash",
        "hhttps://halykmarket.kz/zhanakorgan",
        "hhttps://halykmarket.kz/zhitikara",
        "hhttps://halykmarket.kz/zhosaly",
        "hhttps://halykmarket.kz/kandyagash",
        "hhttps://halykmarket.kz/kosshy",
        "hhttps://halykmarket.kz/kulan",
        "hhttps://halykmarket.kz/kurchatov",
        "hhttps://halykmarket.kz/makinsk",
        "hhttps://halykmarket.kz/martuk",
        "hhttps://halykmarket.kz/merke",
        "hhttps://halykmarket.kz/priozersk",
        "hhttps://halykmarket.kz/sarykemer",
        "hhttps://halykmarket.kz/usharal",
        "hhttps://halykmarket.kz/ushtobe",
        "hhttps://halykmarket.kz/khromtau",
        "hhttps://halykmarket.kz/chundzha",
        "hhttps://halykmarket.kz/shalkar%20(aktyubinskaya%20obl)",
        "hhttps://halykmarket.kz/shakhtinsk",
        "hhttps://halykmarket.kz/shelek",
        "hhttps://halykmarket.kz/zachagansk",
        "hhttps://halykmarket.kz/baidibek-bi",
        "hhttps://halykmarket.kz/raiymbek",
        "hhttps://halykmarket.kz/uzinagash",
        "hhttps://halykmarket.kz/tasboget",
        "hhttps://halykmarket.kz/otegen-batyr",
        "hhttps://halykmarket.kz/ridder",
        "hhttps://halykmarket.kz/shuchinsk",
    ].to_vec();

    let start = Instant::now();

    let mut caps = DesiredCapabilities::chrome();

    caps.set_binary("/usr/bin/chromium")?;

    //caps.add_arg("--headless=new")?;

    let driver = WebDriver::new("http://localhost:9515", caps).await?;

    driver.goto("https://halykmarket.kz/").await?;

    sleep(Duration::from_millis(10000));
    
    let await_button = driver.find(By::Css("button[class='action-button h-button-new h-button-new--success h-button-new--primary h-button-new--l']")).await?;
    await_button.click().await?;

    //process_products(&driver, "https://halykmarket.kz/category/sredstva-dlya-uhoda-za-obuvyu").await?;
    //process_jewelry_products(&driver, "https://halykmarket.kz/category/zaponki-i-zazhimy").await?;
    process_products_promotion(&driver, "https://halykmarket.kz/category/telefoni-i-gadzheti?sort=popular-desc").await?;

    //let cities = load_cities(&driver).await?;

    //println!("cities: {:#?}", cities);

    driver.quit().await?;
    let end = Instant::now();
    let duration = end.duration_since(start);

    println!("Время работы программы: {:?}", duration);
    Ok(())
}
