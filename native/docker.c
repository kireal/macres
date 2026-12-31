// Bounded local Docker GET. The macOS system libcurl handles HTTP framing,
// including chunked transfer encoding. No CLI, inherited proxy or redirects.
#include <curl/curl.h>
#include <pthread.h>
#include <stddef.h>
#include <stdint.h>

typedef size_t (*MRWriteFn)(const unsigned char *data, size_t len, void *ctx);

typedef struct {
    MRWriteFn write;
    void *ctx;
} MRBody;

static size_t receive(char *data, size_t size, size_t count, void *context) {
    MRBody *body = context;
    if (!size || count > SIZE_MAX / size) return 0;
    size_t n = size * count;
    return body->write((const unsigned char *)data, n, body->ctx);
}

static pthread_once_t once = PTHREAD_ONCE_INIT;
static int initialized;
static void prepare(void) {
    initialized = curl_global_init(CURL_GLOBAL_DEFAULT) == CURLE_OK;
}

void *mr_docker_open(const char *socket) {
    if (pthread_once(&once, prepare) || !initialized || !socket) return NULL;
    CURL *curl = curl_easy_init();
    if (!curl) return NULL;
    if (curl_easy_setopt(curl, CURLOPT_UNIX_SOCKET_PATH, socket) != CURLE_OK ||
        curl_easy_setopt(curl, CURLOPT_PROXY, "") != CURLE_OK ||
        curl_easy_setopt(curl, CURLOPT_FOLLOWLOCATION, 0L) != CURLE_OK ||
        curl_easy_setopt(curl, CURLOPT_NOSIGNAL, 1L) != CURLE_OK ||
        curl_easy_setopt(curl, CURLOPT_WRITEFUNCTION, receive) != CURLE_OK) {
        curl_easy_cleanup(curl);
        return NULL;
    }
    return curl;
}

void mr_docker_close(void *handle) {
    if (handle) curl_easy_cleanup((CURL *)handle);
}

// Only compiled-in endpoints and validated 64-digit hex IDs reach this bridge.
// The CURL handle and callback context are borrowed exclusively for this call.
int mr_docker_get(void *handle, const char *url, long timeout_ms,
                  MRWriteFn write, void *ctx, long *status) {
    if (!handle || !url || !write || !status || timeout_ms <= 0) return 0;
    *status = 0;
    CURL *curl = (CURL *)handle;
    MRBody body = {write, ctx};
    if (curl_easy_setopt(curl, CURLOPT_TIMEOUT_MS, timeout_ms) == CURLE_OK &&
        curl_easy_setopt(curl, CURLOPT_WRITEDATA, &body) == CURLE_OK &&
        curl_easy_setopt(curl, CURLOPT_URL, url) == CURLE_OK &&
        curl_easy_perform(curl) == CURLE_OK &&
        curl_easy_getinfo(curl, CURLINFO_RESPONSE_CODE, status) == CURLE_OK &&
        *status == 200) {
        return 1;
    }
    return 0;
}
