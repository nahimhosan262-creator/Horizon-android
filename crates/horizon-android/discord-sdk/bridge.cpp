#define DISCORDPP_IMPLEMENTATION
#include "include/discordpp.h"

#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <utility>

namespace {
constexpr uint64_t kApplicationId = 1575461003578052648ULL;
std::mutex lifecycle_mutex;
std::mutex activity_mutex;
std::thread worker;
std::atomic<bool> stop_requested{false};
std::string requested_details;
std::string requested_state;
bool activity_changed = false;

void publish(discordpp::Client& client, const std::string& details, const std::string& state) {
    discordpp::Activity activity;
    activity.SetType(discordpp::ActivityTypes::Playing);
    activity.SetDetails(details);
    activity.SetState(state);
    client.UpdateRichPresence(std::move(activity), [](discordpp::ClientResult result) {
        if (!result.Successful()) {
            std::fprintf(stderr, "Discord presence update failed: %s\n",
                         result.ToString().c_str());
        }
    });
}

void run() {
    try {
        auto client = std::make_unique<discordpp::Client>();
        client->SetApplicationId(kApplicationId);

        auto* client_ptr = client.get();
        bool ready = false;
        client->SetStatusChangedCallback(
            [client_ptr, &ready](discordpp::Client::Status status,
                                 discordpp::Client::Error, int32_t) {
                if (status != discordpp::Client::Status::Ready) {
                    return;
                }
                ready = true;
                std::string details;
                std::string state;
                {
                    std::lock_guard lock(activity_mutex);
                    details = requested_details;
                    state = requested_state;
                }
                publish(*client_ptr, details, state);
            });

        auto verifier = client->CreateAuthorizationCodeVerifier();
        std::string code_verifier = verifier.Verifier();
        discordpp::AuthorizationArgs args;
        args.SetClientId(kApplicationId);
        args.SetScopes(discordpp::Client::GetDefaultPresenceScopes());
        args.SetCodeChallenge(verifier.Challenge());
        client->Authorize(
            std::move(args),
            [client_ptr, code_verifier = std::move(code_verifier)](
                discordpp::ClientResult result, std::string code, std::string redirect_uri) {
                if (!result.Successful()) {
                    std::fprintf(stderr, "Discord authorization failed: %s\n",
                                 result.ToString().c_str());
                    return;
                }
                client_ptr->GetToken(
                    kApplicationId, code, code_verifier, redirect_uri,
                    [client_ptr](discordpp::ClientResult token_result, std::string access_token,
                                 std::string, discordpp::AuthorizationTokenType token_type, int32_t,
                                 std::string) {
                        if (!token_result.Successful()) {
                            std::fprintf(stderr, "Discord token request failed: %s\n",
                                         token_result.ToString().c_str());
                            return;
                        }
                        client_ptr->UpdateToken(
                            token_type, std::move(access_token),
                            [client_ptr](discordpp::ClientResult update_result) {
                                if (update_result.Successful()) {
                                    client_ptr->Connect();
                                } else {
                                    std::fprintf(stderr, "Discord token update failed: %s\n",
                                                 update_result.ToString().c_str());
                                }
                            });
                    });
            });

        while (!stop_requested.load(std::memory_order_acquire)) {
            std::string details;
            std::string state;
            bool changed;
            {
                std::lock_guard lock(activity_mutex);
                details = requested_details;
                state = requested_state;
                changed = std::exchange(activity_changed, false);
            }
            if (ready && changed) {
                publish(*client, details, state);
            }
            discordpp::RunCallbacks();
            std::this_thread::sleep_for(std::chrono::milliseconds(100));
        }

        client->ClearRichPresence();
        discordpp::RunCallbacks();
    } catch (const std::exception& error) {
        std::fprintf(stderr, "Discord presence stopped: %s\n", error.what());
    } catch (...) {
        std::fprintf(stderr, "Discord presence stopped after an unknown error\n");
    }
}
}  // namespace

extern "C" __attribute__((visibility("default"))) void horizon_discord_start() {
    try {
        std::lock_guard lock(lifecycle_mutex);
        if (worker.joinable()) {
            return;
        }
        stop_requested.store(false, std::memory_order_release);
        worker = std::thread(run);
    } catch (const std::exception& error) {
        std::fprintf(stderr, "Discord presence could not start: %s\n", error.what());
    } catch (...) {
        std::fprintf(stderr, "Discord presence could not start\n");
    }
}

extern "C" __attribute__((visibility("default"))) void horizon_discord_update(
    const char* details, const char* state) {
    if (details == nullptr || state == nullptr) {
        return;
    }
    try {
        std::lock_guard lock(activity_mutex);
        requested_details = details;
        requested_state = state;
        activity_changed = true;
    } catch (...) {
        std::fprintf(stderr, "Discord presence update could not be queued\n");
    }
}

extern "C" __attribute__((visibility("default"))) void horizon_discord_stop() {
    try {
        std::lock_guard lock(lifecycle_mutex);
        if (!worker.joinable()) {
            return;
        }
        stop_requested.store(true, std::memory_order_release);
        worker.join();
    } catch (const std::exception& error) {
        std::fprintf(stderr, "Discord presence could not stop: %s\n", error.what());
    } catch (...) {
        std::fprintf(stderr, "Discord presence could not stop\n");
    }
}
