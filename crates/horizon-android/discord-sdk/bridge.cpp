#define DISCORDPP_IMPLEMENTATION
#include "include/discordpp.h"
#include <cstdint>
#include <cstdio>
#include <memory>
#include <utility>

static std::unique_ptr<discordpp::Client> client;

extern "C" void horizon_discord_update() {
    if (!client) return;

    discordpp::Activity activity;
    activity.SetType(discordpp::ActivityTypes::Playing);
    activity.SetDetails("Playing horizon launcher");
    activity.SetState("Minecraft rust 26.3");

    client->UpdateRichPresence(std::move(activity),
        [](discordpp::ClientResult result) {
            if (!result.Successful()) {
                std::fprintf(stderr,
                    "Discord presence failed: %s\n",
                    result.ToString().c_str());
            } else {
                std::fprintf(stderr, "Discord presence updated\n");
            }
        });
}

extern "C" void horizon_discord_init(uint64_t app_id) {
    if (client) return;

    const int major = discordpp::Client::GetVersionMajor();
    const int minor = discordpp::Client::GetVersionMinor();

    std::fprintf(stderr, "Discord Social SDK: %d.%d.%d\n",
        major, minor, discordpp::Client::GetVersionPatch());

    if (major < 1 || (major == 1 && minor < 10)) {
        std::fprintf(stderr,
            "Discord Android unauthenticated presence requires SDK 1.10+\n");
        return;
    }

    client = std::make_unique<discordpp::Client>();
    client->SetApplicationId(app_id);
    horizon_discord_update();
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
