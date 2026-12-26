use serde_json::{json, Value};

use crate::common::error::AppError;
use crate::mcp::protocol::{McpPromptArgument, McpPromptDefinition};

pub fn list_prompts() -> Vec<McpPromptDefinition> {
    vec![McpPromptDefinition {
        name: "onboard_organization",
        description:
            "Guided workflow to create and configure a new legal entity in the accounting platform.",
        arguments: vec![
            McpPromptArgument {
                name: "country_code",
                description: "ISO 3166-1 alpha-2 country code (e.g. US, GB, IN, AE)",
                required: true,
            },
            McpPromptArgument {
                name: "functional_currency",
                description: "ISO 4217 currency code (e.g. USD, GBP, INR, AED)",
                required: true,
            },
        ],
    }]
}

pub fn get_prompt(name: &str, args: Option<Value>) -> Result<Value, AppError> {
    match name {
        "onboard_organization" => {
            let country = args
                .as_ref()
                .and_then(|v| v.get("country_code"))
                .and_then(|v| v.as_str())
                .unwrap_or("US");
            let currency = args
                .as_ref()
                .and_then(|v| v.get("functional_currency"))
                .and_then(|v| v.as_str())
                .unwrap_or("USD");

            Ok(json!({
                "description": "Guided organization onboarding workflow",
                "messages": [
                    {
                        "role": "user",
                        "content": {
                            "type": "text",
                            "text": format!(
                                "Please onboard a new organization in country '{}' with functional currency '{}'. First call `currency_list` to confirm currency support, then call `organization_create` with the legal name, code, country_code, functional_currency, and appropriate accounting_framework (e.g., us_gaap for US, ifrs for international).",
                                country, currency
                            )
                        }
                    }
                ]
            }))
        }
        _ => Err(AppError::NotFound(format!("Unknown MCP prompt '{}'", name))),
    }
}
