//! Why a request that could send an email sent none.
//!
//! Endpoints that take an address from anyone answer the same whether or
//! not an email goes out, so the reason is only in the server log. It is
//! logged at info, with the purpose and the recipient's domain: never the
//! address, which would make the log an account directory.

use crate::email_token::EmailTokenPurpose;

/// Why no email was sent for a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoEmailReason {
    /// The address has no email+password sign-in (unknown, or used only
    /// through OAuth or a wallet)
    NoPasswordSignIn,
    /// A verification resend for an address that is already verified
    AlreadyVerified,
    /// An address added from settings already belongs to an identity
    AddressClaimed,
    /// An email of this purpose went to the address within the cooldown
    Cooldown,
    /// The address reached the daily cap for this purpose
    DailyCap,
    /// A concurrent request for the same address sent the email
    Raced,
}

impl NoEmailReason {
    /// Stable name, as logged.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::NoPasswordSignIn => "no_password_sign_in",
            Self::AlreadyVerified => "already_verified",
            Self::AddressClaimed => "address_claimed",
            Self::Cooldown => "cooldown",
            Self::DailyCap => "daily_cap",
            Self::Raced => "raced",
        }
    }
}

/// Log that no email of `purpose` was sent to `email`, and why.
pub(crate) fn log_no_email(purpose: EmailTokenPurpose, reason: NoEmailReason, email: &str) {
    tracing::info!(
        purpose = purpose.as_str(),
        reason = reason.as_str(),
        recipient_domain = recipient_domain(email),
        "No email sent"
    );
}

/// The part after the last `@`, enough to match a user's report by time
/// and provider without naming the person.
fn recipient_domain(address: &str) -> &str {
    address
        .rsplit_once('@')
        .map_or("unknown", |(_, domain)| domain)
}
