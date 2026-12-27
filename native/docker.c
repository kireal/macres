// Bounded local Docker GET. The macOS system libcurl handles HTTP framing,
// including chunked transfer encoding. No CLI, inherited proxy or redirects.
#include <curl/curl.h>
#include <pthread.h>
#include <stdint.h>
#include <string.h>

typedef struct {
    unsigned char *bytes;
    size_t used, capacity;
} MRBody;

static size_t receive(char *data, size_t size, size_t count, void *context) {
    MRBody *body = context;
    if (!size || count > (body->capacity - body->used) / size) return 0;
    size_t n = size * count;
    memcpy(body->bytes + body->used, data, n);
    body->used += n;
    return n;
}

static pthread_once_t once = PTHREAD_ONCE_INIT;
static int initialized;
static void prepare(void) {
    initialized = curl_global_init(CURL_GLOBAL_DEFAULT) == CURLE_OK;
}

// Only compiled-in endpoints and validated 64-digit hex IDs reach this bridge.
// All buffers are borrowed exclusively and synchronously for this call.
size_t mr_docker_get(const char *socket, const char *url, long timeout_ms,
                     unsigned char *out, size_t capacity, long *status) {
    if (pthread_once(&once, prepare) || !initialized || timeout_ms <= 0) return 0;
    CURL *curl = curl_easy_init();
    if (!curl) return 0;
    MRBody body = {out, 0, capacity};
    size_t result = 0;
    if (curl_easy_setopt(curl, CURLOPT_UNIX_SOCKET_PATH, socket) == CURLE_OK &&
        curl_easy_setopt(curl, CURLOPT_PROXY, "") == CURLE_OK &&
        curl_easy_setopt(curl, CURLOPT_FOLLOWLOCATION, 0L) == CURLE_OK &&
        curl_easy_setopt(curl, CURLOPT_NOSIGNAL, 1L) == CURLE_OK &&
        curl_easy_setopt(curl, CURLOPT_TIMEOUT_MS, timeout_ms) == CURLE_OK &&
        curl_easy_setopt(curl, CURLOPT_WRITEFUNCTION, receive) == CURLE_OK &&
        curl_easy_setopt(curl, CURLOPT_WRITEDATA, &body) == CURLE_OK &&
        curl_easy_setopt(curl, CURLOPT_URL, url) == CURLE_OK &&
        curl_easy_perform(curl) == CURLE_OK &&
        curl_easy_getinfo(curl, CURLINFO_RESPONSE_CODE, status) == CURLE_OK &&
        *status == 200) {
        result = body.used;
    }
    curl_easy_cleanup(curl);
    return result;
}
