#define DISCORDPP_IMPLEMENTATION
#include "include/discordpp.h"
#include <cstdint>
#include <memory>
#include <utility>

static std::unique_ptr<discordpp::Client> client;

extern "C" void horizon_discord_init(uint64_t app_id) {
    client = std::make_unique<discordpp::Client>();
    client->SetApplicationId(app_id);
}

extern "C" void horizon_discord_update() {
    if (!client) return;

    discordpp::Activity activity;
    activity.SetType(discordpp::ActivityTypes::Playing);
    activity.SetDetails("Configuring Minecraft Rust 26.3");
    activity.SetState("Horizon Launcher");

    client->UpdateRichPresence(std::move(activity),
        [](discordpp::ClientResult result) {});
}

extern "C" void horizon_discord_callbacks() {
    discordpp::RunCallbacks();
}

extern "C" void horizon_discord_clear() {
    if (client) {
        client->ClearRichPresence();
        discordpp::RunCallbacks();
        client.reset();
    }
}
