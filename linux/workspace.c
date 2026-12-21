#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wayland-client.h>
#include "ext.h"
#include "cosmic.h"

struct workspace {
    struct zcosmic_workspace_handle_v2 *handle;
    uint32_t active, enabled, allowed;
    struct workspace *next;
};

static struct ext_workspace_manager_v1 *manager;
static struct zcosmic_workspace_manager_v2 *cosmic;
static struct workspace *workspaces;

static int event(const void *implementation, void *proxy, uint32_t op, const struct wl_message *message,
                 union wl_argument *args) {
    struct workspace *ws = wl_proxy_get_user_data(proxy);
    if (!strcmp(message->name, "tiling_state"))
        ws->enabled = args[0].u;
    if (!strcmp(message->name, "removed"))
        ws->active = 0;
    if (proxy == (void *)ws->handle) {
        if (!strcmp(message->name, "capabilities"))
            ws->allowed = args[0].u & ZCOSMIC_WORKSPACE_HANDLE_V2_WORKSPACE_CAPABILITIES_SET_TILING_STATE;
    } else if (!strcmp(message->name, "state")) {
        ws->active = args[0].u & EXT_WORKSPACE_HANDLE_V1_STATE_ACTIVE;
    }
    return 0;
}

static int created(const void *implementation, void *proxy, uint32_t op, const struct wl_message *message,
                   union wl_argument *args) {
    if (strcmp(message->name, "workspace"))
        return 0;
    struct workspace *ws = calloc(1, sizeof(*ws));
    ws->next = workspaces;
    workspaces = ws;
    struct ext_workspace_handle_v1 *handle = (void *)args[0].o;
    ws->handle = zcosmic_workspace_manager_v2_get_cosmic_workspace(cosmic, handle);
    wl_proxy_add_dispatcher((void *)handle, event, NULL, ws);
    wl_proxy_add_dispatcher((void *)ws->handle, event, NULL, ws);
    return 0;
}

static void bind_global(void *opaque, struct wl_registry *registry, uint32_t id, const char *interface,
                        uint32_t version) {
    if (!strcmp(interface, ext_workspace_manager_v1_interface.name))
        manager = wl_registry_bind(registry, id, &ext_workspace_manager_v1_interface, 1);
    if (!strcmp(interface, zcosmic_workspace_manager_v2_interface.name) && version >= 2)
        cosmic = wl_registry_bind(registry, id, &zcosmic_workspace_manager_v2_interface, 2);
}

static void removed(void *opaque, struct wl_registry *registry, uint32_t id) {}

int main(int argc, char **argv) {
    if (argc != 2)
        return 2;
    int status = !strcmp(argv[1], "status");
    int automatic = !strcmp(argv[1], "auto");
    if (!status && !automatic && strcmp(argv[1], "snap"))
        return 2;
    struct wl_display *display = wl_display_connect(NULL);
    if (!display)
        return 1;
    struct wl_registry *registry = wl_display_get_registry(display);
    const struct wl_registry_listener listener = {bind_global, removed};
    wl_registry_add_listener(registry, &listener, NULL);
    if (wl_display_roundtrip(display) < 0 || !manager || !cosmic)
        return 1;
    wl_proxy_add_dispatcher((void *)manager, created, NULL, NULL);
    if (wl_display_roundtrip(display) < 0 || wl_display_roundtrip(display) < 0)
        return 1;
    int count = 0;
    for (struct workspace *ws = workspaces; ws; ws = ws->next) {
        if (!ws->active)
            continue;
        count++;
        if (status)
            puts(ws->enabled ? "auto" : "snap");
        else if (ws->enabled != automatic) {
            if (!ws->allowed)
                return 1;
            zcosmic_workspace_handle_v2_set_tiling_state(ws->handle, automatic);
        }
    }
    if (!count)
        return 1;
    if (!status) {
        ext_workspace_manager_v1_commit(manager);
        if (wl_display_roundtrip(display) < 0)
            return 1;
        for (struct workspace *ws = workspaces; ws; ws = ws->next)
            if (ws->active && ws->enabled != automatic)
                return 1;
    }
    wl_display_disconnect(display);
    return 0;
}
