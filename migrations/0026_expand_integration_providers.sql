-- 0026_expand_integration_providers.sql
-- Expands supported external accounting and ERP integration providers to 16 platforms:
-- QuickBooks Online, Xero, DATEV, Zoho Books, Sage, Exact Online, FreshBooks, Wave,
-- Microsoft Dynamics 365 Business Central, Odoo, SAP Business One, AFAS Profit,
-- Oracle NetSuite, MYOB Business, FreeAgent, and TallyPrime.

ALTER TABLE integrations
    DROP CONSTRAINT IF EXISTS integrations_provider_check;

ALTER TABLE integrations
    ADD CONSTRAINT integrations_provider_check CHECK (provider IN (
        'quickbooks_online',
        'xero',
        'datev',
        'zoho_books',
        'sage',
        'exact_online',
        'freshbooks',
        'wave',
        'dynamics_365',
        'odoo',
        'sap_business_one',
        'afas',
        'netsuite',
        'myob',
        'freeagent',
        'tally_prime'
    ));
