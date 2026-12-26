// One libcurl multi handle per existing Rust worker. No subprocess, producer
// thread, or unbounded queue. Pause the socket when the consumer falls behind.
#include <curl/curl.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>

typedef struct {
    CURL *easy;
    CURLM *multi;
    struct curl_slist *request;
    size_t pos, used, header_len;
    bool paused, done, failed, body;
    char headers[65536];
    unsigned char bytes[4*CURL_MAX_WRITE_SIZE];
} Stream;

int nut_curl_init(void) { return curl_global_init(CURL_GLOBAL_DEFAULT); }

static size_t receive(char *ptr, size_t size, size_t count, void *ctx) {
    Stream *s = ctx;
    size_t n = count*size;
    s->body = true;
    if (n > sizeof(s->bytes)-s->used) {
        s->paused = true;
        return CURL_WRITEFUNC_PAUSE;
    }
    memcpy(s->bytes+s->used,ptr,n);
    s->used += n;
    return n;
}

static size_t header(char *ptr, size_t size, size_t count, void *ctx) {
    Stream *s = ctx;
    size_t n = count*size;
    if (s->body) return n; // trailers cannot change metadata after validation
    if (n >= 5 && !memcmp(ptr,"HTTP/",5)) s->header_len = 0;
    if (n >= sizeof(s->headers)-s->header_len) return 0;
    memcpy(s->headers+s->header_len,ptr,n);
    s->header_len += n;
    s->headers[s->header_len] = 0;
    return n;
}

void nut_close(Stream *s) {
    if (!s) return;
    if (s->multi && s->easy) curl_multi_remove_handle(s->multi,s->easy);
    if (s->easy) curl_easy_cleanup(s->easy);
    if (s->multi) curl_multi_cleanup(s->multi);
    curl_slist_free_all(s->request);
    free(s);
}

static bool fill(Stream *s) {
    if (s->paused) {
        s->paused = false;
        if (curl_easy_pause(s->easy,CURLPAUSE_CONT) != CURLE_OK) return false;
    }
    while (!s->done && !s->used) {
        int running, remaining;
        if (curl_multi_perform(s->multi,&running) != CURLM_OK) return false;
        CURLMsg *msg;
        while ((msg=curl_multi_info_read(s->multi,&remaining))) {
            if (msg->msg == CURLMSG_DONE) {
                s->done = true;
                s->failed = msg->data.result != CURLE_OK;
            }
        }
        if (!s->done && !s->used &&
            curl_multi_poll(s->multi,NULL,0,500,NULL) != CURLM_OK) return false;
    }
    return s->used || !s->failed;
}

#define SET(option,value) do { if (curl_easy_setopt(s->easy,option,value) != CURLE_OK) goto fail; } while (0)
Stream *nut_request(const char *url, const char *agent, char *headers,
                    const char *proxy, const char *auth, const char *proxy_auth,
                    const char *ip, int secure, int *status, const char **raw, char *error) {
    Stream *s = calloc(1,sizeof(Stream));
    if (!s) return NULL;
    s->easy = curl_easy_init();
    s->multi = curl_multi_init();
    if (!s->easy || !s->multi) goto fail;
    SET(CURLOPT_ERRORBUFFER,error);
    SET(CURLOPT_NOSIGNAL,1L);
    SET(CURLOPT_URL,url);
    SET(CURLOPT_USERAGENT,agent);
    SET(CURLOPT_CONNECTTIMEOUT,12L);
    SET(CURLOPT_LOW_SPEED_LIMIT,1L);
    SET(CURLOPT_LOW_SPEED_TIME,30L);
    SET(CURLOPT_SUPPRESS_CONNECT_HEADERS,1L);
    SET(CURLOPT_FOLLOWLOCATION,auth ? 0L : 1L);
    SET(CURLOPT_MAXREDIRS,10L);
#if LIBCURL_VERSION_NUM >= 0x075500
    SET(CURLOPT_PROTOCOLS_STR,"http,https");
    SET(CURLOPT_REDIR_PROTOCOLS_STR,secure ? "https" : "http,https");
#else
    SET(CURLOPT_PROTOCOLS,(long)(CURLPROTO_HTTP | CURLPROTO_HTTPS));
    SET(CURLOPT_REDIR_PROTOCOLS,(long)(CURLPROTO_HTTPS | (secure ? 0 : CURLPROTO_HTTP)));
#endif
    if (auth) SET(CURLOPT_USERPWD,auth);
    if (proxy_auth) SET(CURLOPT_PROXYUSERPWD,proxy_auth);
    if (proxy) {
        SET(CURLOPT_PROXY,proxy);
        SET(CURLOPT_NOPROXY,"");
    }
    if (ip) {
        SET(CURLOPT_INTERFACE,ip);
        SET(CURLOPT_IPRESOLVE,(long)(strchr(ip,':') ? CURL_IPRESOLVE_V6 : CURL_IPRESOLVE_V4));
    }
    for (char *p=headers; *p;) {
        char *end=strstr(p,"\r\n");
        if (!end) goto fail;
        *end=0;
        struct curl_slist *next=curl_slist_append(s->request,p);
        if (!next) goto fail;
        s->request=next;
        p=end+2;
    }
    SET(CURLOPT_HTTPHEADER,s->request);
    SET(CURLOPT_WRITEFUNCTION,receive);
    SET(CURLOPT_WRITEDATA,s);
    SET(CURLOPT_HEADERFUNCTION,header);
    SET(CURLOPT_HEADERDATA,s);
    if (curl_multi_add_handle(s->multi,s->easy)!=CURLM_OK || !fill(s)) goto fail;
    long code=0;
    if (curl_easy_getinfo(s->easy,CURLINFO_RESPONSE_CODE,&code)!=CURLE_OK || !code) goto fail;
    if (ip) {
        char *local=NULL;
        if (curl_easy_getinfo(s->easy,CURLINFO_LOCAL_IP,&local)!=CURLE_OK ||
            !local || strcmp(local,ip)) goto fail;
    }
    SET(CURLOPT_ERRORBUFFER,NULL);
    *status=(int)code;
    *raw=s->headers;
    return s;
fail:
    nut_close(s);
    return NULL;
}

int nut_read(Stream *s, unsigned char *dest, size_t cap) {
    if (s->pos==s->used) {
        s->pos=s->used=0;
        if (!fill(s)) return -1;
    }
    size_t n=s->used-s->pos;
    if (n>cap) n=cap;
    memcpy(dest,s->bytes+s->pos,n);
    s->pos+=n;
    return (int)n;
}
