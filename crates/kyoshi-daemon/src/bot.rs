/// Sends a chat message as the bot. The sender and quota governor arrive in milestone 2.5;
/// until then replies are only logged.
pub fn send(text: &str) {
    tracing::info!(%text, "bot reply (sender not built yet)");
}
