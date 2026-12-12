#define DISCORDPP_IMPLEMENTATION
#include "include/discordpp.h"
#include <cstdint>
#include <cstdio>
#include <memory>
#include <string>
#include <utility>

static constexpr uint64_t APP_ID = 1575461003578052648ULL;
static std::unique_ptr<discordpp::Client> client;
static std::string code_verifier;

extern "C" void horizon_discord_update() {
    if (!client) return;

    discordpp::Activity activity;
    activity.SetType(discordpp::ActivityTypes::Playing);
    activity.SetDetails("Playing horizon launcher");
    activity.SetState("Minecraft rust 26.3");

    client->UpdateRichPresence(std::move(activity),
        [](discordpp::ClientResult result) {
            if (!result.Successful())
                std::fprintf(stderr, "Discord presence update failed: %s\n",
                             result.ToString().c_str());
        });
}

extern "C" void horizon_discord_init(uint64_t app_id) {
    if (client) return;

    client = std::make_unique<discordpp::Client>();
    const uint64_t id = app_id ? app_id : APP_ID;
    client->SetApplicationId(id);

    client->SetStatusChangedCallback(
        [](discordpp::Client::Status status,
           discordpp::Client::Error, int32_t) {
            if (status == discordpp::Client::Status::Ready)
                horizon_discord_update();
        });

    auto verifier = client->CreateAuthorizationCodeVerifier();
    code_verifier = verifier.Verifier();

    discordpp::AuthorizationArgs args;
    args.SetClientId(id);
    args.SetScopes(discordpp::Client::GetDefaultPresenceScopes());
    args.SetCodeChallenge(verifier.Challenge());

    client->Authorize(std::move(args),
        [](discordpp::ClientResult result,
           std::string code, std::string redirect_uri) {
            if (!result.Successful() || !client) return;

            client->GetToken(APP_ID, code, code_verifier, redirect_uri,
                [](discordpp::ClientResult token_result,
                   std::string access_token, std::string,
                   discordpp::AuthorizationTokenType token_type,
                   int32_t, std::string) {
                    if (!token_result.Successful() || !client) return;

                    client->UpdateToken(token_type, std::move(access_token),
                        [](discordpp::ClientResult update_result) {
                            if (update_result.Successful() && client)
                                client->Connect();
                        });
                });
        });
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
    code_verifier.clear();
}
