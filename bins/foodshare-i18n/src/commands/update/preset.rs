//! Preset translations for common locales.
//!
//! These are hardcoded translations for common missing keys, split out
//! of the original 521-line `update.rs` (no behavior change).

use std::collections::HashMap;

#[allow(clippy::too_many_lines)]
/// Get preset translations for common locales
/// These are hardcoded translations for common missing keys
pub(super) fn get_preset_translations(locale: &str) -> Option<serde_json::Value> {
    // Common keys that are often missing
    let common_keys: HashMap<&str, HashMap<&str, &str>> = [
        (
            "de",
            [
                ("ab_testing", "A/B-Tests"),
                ("about", "Über"),
                ("account", "Konto"),
                ("analytics", "Analytik"),
                ("challenges", "Herausforderungen"),
                ("dashboard", "Dashboard"),
                ("explore", "Entdecken"),
                ("listings", "Angebote"),
                ("overview", "Übersicht"),
                ("reports", "Berichte"),
                ("send", "Senden"),
                ("statistics", "Statistiken"),
                ("users", "Benutzer"),
                ("yes", "Ja"),
            ]
            .into_iter()
            .collect(),
        ),
        (
            "es",
            [
                ("ab_testing", "Pruebas A/B"),
                ("about", "Acerca de"),
                ("account", "Cuenta"),
                ("analytics", "Analítica"),
                ("challenges", "Desafíos"),
                ("dashboard", "Panel"),
                ("explore", "Explorar"),
                ("listings", "Anuncios"),
                ("overview", "Resumen"),
                ("reports", "Informes"),
                ("send", "Enviar"),
                ("statistics", "Estadísticas"),
                ("users", "Usuarios"),
                ("yes", "Sí"),
            ]
            .into_iter()
            .collect(),
        ),
        (
            "fr",
            [
                ("ab_testing", "Tests A/B"),
                ("about", "À propos"),
                ("account", "Compte"),
                ("analytics", "Analytique"),
                ("challenges", "Défis"),
                ("dashboard", "Tableau de bord"),
                ("explore", "Explorer"),
                ("listings", "Annonces"),
                ("overview", "Aperçu"),
                ("reports", "Rapports"),
                ("send", "Envoyer"),
                ("statistics", "Statistiques"),
                ("users", "Utilisateurs"),
                ("yes", "Oui"),
            ]
            .into_iter()
            .collect(),
        ),
        (
            "ru",
            [
                ("ab_testing", "A/B тестирование"),
                ("about", "О приложении"),
                ("account", "Аккаунт"),
                ("analytics", "Аналитика"),
                ("challenges", "Вызовы"),
                ("dashboard", "Панель"),
                ("explore", "Обзор"),
                ("listings", "Объявления"),
                ("overview", "Обзор"),
                ("reports", "Отчёты"),
                ("send", "Отправить"),
                ("statistics", "Статистика"),
                ("users", "Пользователи"),
                ("yes", "Да"),
            ]
            .into_iter()
            .collect(),
        ),
        (
            "uk",
            [
                ("ab_testing", "A/B тестування"),
                ("about", "Про додаток"),
                ("account", "Обліковий запис"),
                ("analytics", "Аналітика"),
                ("challenges", "Виклики"),
                ("dashboard", "Панель"),
                ("explore", "Огляд"),
                ("listings", "Оголошення"),
                ("overview", "Огляд"),
                ("reports", "Звіти"),
                ("send", "Надіслати"),
                ("statistics", "Статистика"),
                ("users", "Користувачі"),
                ("yes", "Так"),
            ]
            .into_iter()
            .collect(),
        ),
        (
            "zh",
            [
                ("ab_testing", "A/B测试"),
                ("about", "关于"),
                ("account", "账户"),
                ("analytics", "分析"),
                ("challenges", "挑战"),
                ("dashboard", "仪表板"),
                ("explore", "探索"),
                ("listings", "列表"),
                ("overview", "概览"),
                ("reports", "报告"),
                ("send", "发送"),
                ("statistics", "统计"),
                ("users", "用户"),
                ("yes", "是"),
            ]
            .into_iter()
            .collect(),
        ),
        (
            "ja",
            [
                ("ab_testing", "A/Bテスト"),
                ("about", "について"),
                ("account", "アカウント"),
                ("analytics", "分析"),
                ("challenges", "チャレンジ"),
                ("dashboard", "ダッシュボード"),
                ("explore", "探索"),
                ("listings", "リスト"),
                ("overview", "概要"),
                ("reports", "レポート"),
                ("send", "送信"),
                ("statistics", "統計"),
                ("users", "ユーザー"),
                ("yes", "はい"),
            ]
            .into_iter()
            .collect(),
        ),
        (
            "ko",
            [
                ("ab_testing", "A/B 테스트"),
                ("about", "정보"),
                ("account", "계정"),
                ("analytics", "분석"),
                ("challenges", "챌린지"),
                ("dashboard", "대시보드"),
                ("explore", "탐색"),
                ("listings", "목록"),
                ("overview", "개요"),
                ("reports", "보고서"),
                ("send", "보내기"),
                ("statistics", "통계"),
                ("users", "사용자"),
                ("yes", "예"),
            ]
            .into_iter()
            .collect(),
        ),
    ]
    .into_iter()
    .collect();

    common_keys.get(locale).map(|keys| {
        let mut map = serde_json::Map::new();
        for (k, v) in keys {
            map.insert(k.to_string(), serde_json::Value::String(v.to_string()));
        }
        serde_json::Value::Object(map)
    })
}
