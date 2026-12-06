pub use discord_sdk as ds;

pub struct Client {
    pub discord: ds::Discord,
    // Keep the watch receiver wheel alive for the lifetime of the IPC client.
    _wheel: ds::wheel::Wheel,
}

pub async fn make_client(app_id: ds::AppId, subs: ds::Subscriptions) -> Result<Client, String> {
    let (wheel, handler) = ds::wheel::Wheel::new(Box::new(|err| {
        eprintln!("Discord SDK wheel error: {:?}", err);
    }));

    let mut user = wheel.user();

    let discord = ds::Discord::new(ds::DiscordApp::PlainId(app_id), subs, Box::new(handler))
        .map_err(|err| format!("Unable to create local Discord IPC client: {}", err))?;

    user.0
        .changed()
        .await
        .map_err(|err| format!("Discord IPC state channel closed before ready: {}", err))?;

    match &*user.0.borrow() {
        ds::wheel::UserState::Connected(_) => {}
        ds::wheel::UserState::Disconnected(err) => {
            return Err(format!("Failed to connect to local Discord client: {}", err));
        }
    }

    Ok(Client {
        discord,
        _wheel: wheel,
    })
}
