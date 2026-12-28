package main

import (
	"bytes"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"html"
	"io"
	"log"
	"math"
	"net"
	"net/http"
	"net/url"
	"os"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"syscall"
	"time"
)

// 通用前缀反代（gh-proxy 风格）：
//   /p/<key>/<scheme>/<host>/<path>?<query>
//   /p/<key>/<host>/<path>            （省略 scheme 默认 https）
// key 来自环境变量 BOOKD_PROXY_KEY，未设置则整条路由关闭。

var errProxyBlockedIP = errors.New("blocked target ip")

var proxyHTTPClient = &http.Client{
	Timeout: 25 * time.Second,
	Transport: &http.Transport{
		Proxy: nil,
		DialContext: (&net.Dialer{
			Timeout: 8 * time.Second,
			Control: func(network, address string, c syscall.RawConn) error {
				host, _, err := net.SplitHostPort(address)
				if err != nil {
					host = address
				}
				ip := net.ParseIP(host)
				if ip == nil || isBlockedIP(ip) {
					return errProxyBlockedIP
				}
				return nil
			},
		}).DialContext,
		TLSHandshakeTimeout:   10 * time.Second,
		ResponseHeaderTimeout: 15 * time.Second,
		MaxIdleConns:          32,
		IdleConnTimeout:       60 * time.Second,
	},
	CheckRedirect: func(req *http.Request, via []*http.Request) error {
		return http.ErrUseLastResponse
	},
}

func registerProxyRoutes(mux *http.ServeMux) {
	mux.HandleFunc("/p/", handleProxy)
}

func proxyKey() string { return strings.TrimSpace(os.Getenv("BOOKD_PROXY_KEY")) }

const proxyDefaultUA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"

// biqug5.com 的 challenge.php 安全验证：脚本伪造一组稳定的浏览器指纹，
// POST action=verify 换 client_fingerprint* cookie，缓存到内存 jar 供后续请求复用。
var (
	proxyCookieMu   sync.Mutex
	proxyCookieJars = map[string]map[string]string{}
)

func proxyJarGet(host string) map[string]string {
	proxyCookieMu.Lock()
	defer proxyCookieMu.Unlock()
	m := proxyCookieJars[host]
	cp := make(map[string]string, len(m))
	for k, v := range m {
		cp[k] = v
	}
	return cp
}

func proxyJarSet(host string, cookies []*http.Cookie) {
	proxyCookieMu.Lock()
	defer proxyCookieMu.Unlock()
	m := proxyCookieJars[host]
	if m == nil {
		m = map[string]string{}
		proxyCookieJars[host] = m
	}
	for _, ck := range cookies {
		if ck.Name != "" && ck.Value != "" {
			m[ck.Name] = ck.Value
		}
	}
}

func proxyMergeJarCookie(req *http.Request, host string) {
	jar := proxyJarGet(host)
	if len(jar) == 0 {
		return
	}
	seen := map[string]bool{}
	parts := []string{}
	if existing := req.Header.Get("Cookie"); existing != "" {
		for _, seg := range strings.Split(existing, ";") {
			seg = strings.TrimSpace(seg)
			if seg == "" {
				continue
			}
			name := seg
			if i := strings.IndexByte(seg, '='); i >= 0 {
				name = seg[:i]
			}
			if v, ok := jar[name]; ok {
				parts = append(parts, name+"="+v)
				seen[name] = true
			} else {
				parts = append(parts, seg)
			}
		}
	}
	for name, v := range jar {
		if !seen[name] {
			parts = append(parts, name+"="+v)
		}
	}
	req.Header.Set("Cookie", strings.Join(parts, "; "))
}

const proxyFingerprintFeatures = "version=2.0|canvas=data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAARgAAAA8CAYAAAA|webgl=Google Inc. (NVIDIA)|ANGLE (NVIDIA, NVIDIA GeForce GTX 1060 Direct3D11 vs_5_0 ps_5_0)|16384|16384|32767x32767|audio=disabled|battery=disabled|webrtc=disabled|screen=1920x1080:24:24:1:1920x1080|timezone=-480:Asia/Shanghai:CST|language=zh-CN|zh-CN,zh|undefined|platform=Win32|" + proxyDefaultUA + "|8|undefined|touch=false|0|false|fonts=Arial,Calibri,Cambria,Consolas,Courier New,Georgia,Microsoft Sans Serif,Segoe UI,Tahoma,Times New Roman,Verdana"

func proxyFingerprintEntropy(s string) float64 {
	freq := map[rune]int{}
	runes := []rune(s)
	for _, c := range runes {
		freq[c]++
	}
	n := float64(len(runes))
	if n == 0 {
		return 0
	}
	var ent float64
	for _, v := range freq {
		p := float64(v) / n
		ent -= p * math.Log2(p)
	}
	return ent
}

func proxyBuildOutRequest(r *http.Request, target *url.URL, body io.Reader, key string) (*http.Request, error) {
	out, err := http.NewRequestWithContext(r.Context(), r.Method, target.String(), body)
	if err != nil {
		return nil, err
	}
	out.Host = target.Host
	out.Header.Set("User-Agent", proxyDefaultUA)
	if v := r.Header.Get("User-Agent"); v != "" {
		out.Header.Set("User-Agent", v)
	}
	if v := r.Header.Get("Accept"); v != "" {
		out.Header.Set("Accept", v)
	} else {
		out.Header.Set("Accept", "*/*")
	}
	for _, h := range []string{"Accept-Language", "Cookie", "Range", "If-Modified-Since", "If-None-Match", "Content-Type"} {
		if v := r.Header.Get(h); v != "" {
			out.Header.Set(h, v)
		}
	}
	if ref := r.Header.Get("Referer"); ref != "" {
		if t := proxyRefToTarget(ref, key); t != "" {
			out.Header.Set("Referer", t)
		}
	}
	proxyMergeJarCookie(out, target.Host)
	return out, nil
}

func isProxyChallengeRedirect(resp *http.Response) bool {
	switch resp.StatusCode {
	case 301, 302, 303, 307, 308:
	default:
		return false
	}
	loc := strings.ToLower(resp.Header.Get("Location"))
	return strings.Contains(loc, "challenge.php")
}

func proxySolveChallenge(base, chURL *url.URL) error {
	ent := proxyFingerprintEntropy(proxyFingerprintFeatures)
	entStr := fmt.Sprintf("%.4f", ent)
	full := proxyFingerprintFeatures + "|entropy=" + entStr
	sum := sha256.Sum256([]byte(full))
	hash := hex.EncodeToString(sum[:])

	form := url.Values{}
	form.Set("action", "verify")
	form.Set("fingerprint_hash", hash)
	form.Set("fingerprint_version", "2.0")
	form.Set("fingerprint_entropy", entStr)
	req, err := http.NewRequest(http.MethodPost, chURL.String(), strings.NewReader(form.Encode()))
	if err != nil {
		return err
	}
	req.Header.Set("User-Agent", proxyDefaultUA)
	req.Header.Set("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8")
	req.Header.Set("Accept", "application/json")
	req.Header.Set("X-Requested-With", "XMLHttpRequest")
	req.Header.Set("Origin", base.Scheme+"://"+base.Host)
	req.Header.Set("Referer", chURL.String())
	resp, err := proxyHTTPClient.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	body = bytes.TrimSpace(bytes.TrimPrefix(body, []byte("\xef\xbb\xbf")))
	var res struct {
		OK      bool   `json:"ok"`
		Message string `json:"message"`
	}
	if err := json.Unmarshal(body, &res); err != nil {
		msg := string(body)
		if len(msg) > 160 {
			msg = msg[:160]
		}
		return fmt.Errorf("bad verify response: %s", msg)
	}
	if !res.OK {
		return errors.New("verify rejected: " + res.Message)
	}
	cookies := resp.Cookies()
	solved := false
	for _, ck := range cookies {
		if ck.Name == "client_fingerprint" {
			solved = true
			break
		}
	}
	if !solved {
		return errors.New("verify ok but no client_fingerprint cookie")
	}
	proxyJarSet(base.Host, cookies)
	log.Printf("proxy challenge solved for %s (%d cookies)", base.Host, len(cookies))
	return nil
}

func handleProxy(w http.ResponseWriter, r *http.Request) {
	key := proxyKey()
	if key == "" {
		http.Error(w, "proxy disabled: BOOKD_PROXY_KEY not set", http.StatusNotFound)
		return
	}
	esc := r.URL.EscapedPath()
	if !strings.HasPrefix(esc, "/p/") {
		http.NotFound(w, r)
		return
	}
	rest := strings.TrimPrefix(esc, "/p/")
	if rest == "" || rest == "/" {
		proxyUsage(w, r.Host)
		return
	}
	var given, tail string
	if i := strings.IndexByte(rest, '/'); i >= 0 {
		given, tail = rest[:i], rest[i+1:]
	} else {
		given = rest
	}
	if subtle.ConstantTimeCompare([]byte(given), []byte(key)) != 1 {
		http.Error(w, "invalid key", http.StatusForbidden)
		return
	}
	if tail == "" {
		proxyUsage(w, r.Host)
		return
	}
	target, err := parseProxyTarget(tail, r.URL.RawQuery)
	if err != nil {
		http.Error(w, "bad target: "+err.Error(), http.StatusBadRequest)
		return
	}
	if err := validateTargetHost(target); err != nil {
		http.Error(w, "blocked host: "+err.Error(), http.StatusForbidden)
		return
	}
	if r.Method != http.MethodGet && r.Method != http.MethodHead && r.Method != http.MethodPost {
		http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
		return
	}
	var body io.Reader
	if r.Method == http.MethodPost {
		body = http.MaxBytesReader(w, r.Body, 4<<20)
	}
	out, err := proxyBuildOutRequest(r, target, body, key)
	if err != nil {
		http.Error(w, "bad request: "+err.Error(), http.StatusBadRequest)
		return
	}
	resp, err := proxyHTTPClient.Do(out)
	if err != nil {
		if errors.Is(err, errProxyBlockedIP) || strings.Contains(err.Error(), errProxyBlockedIP.Error()) {
			http.Error(w, "blocked target", http.StatusForbidden)
			return
		}
		http.Error(w, "upstream error: "+err.Error(), http.StatusBadGateway)
		return
	}
	for tries := 0; r.Method == http.MethodGet && tries < 2 && isProxyChallengeRedirect(resp); tries++ {
		chURL, perr := target.Parse(resp.Header.Get("Location"))
		if perr != nil || chURL.Host != target.Host {
			break
		}
		if serr := proxySolveChallenge(target, chURL); serr != nil {
			log.Printf("proxy challenge solve failed for %s: %v", target.Host, serr)
			break
		}
		resp.Body.Close()
		out2, _ := proxyBuildOutRequest(r, target, nil, key)
		resp, err = proxyHTTPClient.Do(out2)
		if err != nil {
			http.Error(w, "upstream error: "+err.Error(), http.StatusBadGateway)
			return
		}
	}
	defer resp.Body.Close()

	h := w.Header()
	for k, vv := range resp.Header {
		lk := strings.ToLower(k)
		switch lk {
		case "connection", "keep-alive", "transfer-encoding", "content-length", "content-encoding", "location":
			continue
		}
		for _, v := range vv {
			h.Add(k, v)
		}
	}
	h.Set("Access-Control-Allow-Origin", "*")
	if loc := resp.Header.Get("Location"); loc != "" {
		if lu, err := target.Parse(loc); err == nil && (lu.Scheme == "http" || lu.Scheme == "https") {
			h.Set("Location", makeProxyPath(key, lu))
		}
	}

	ct := strings.ToLower(resp.Header.Get("Content-Type"))
	isHTML := strings.Contains(ct, "text/html") || strings.Contains(ct, "application/xhtml+xml")
	isCSS := strings.Contains(ct, "text/css")
	if (isHTML || isCSS) && r.Method != http.MethodHead {
		data, err := io.ReadAll(io.LimitReader(resp.Body, 6<<20))
		if err != nil {
			http.Error(w, "upstream read error", http.StatusBadGateway)
			return
		}
		if isHTML {
			data = rewriteHTML(data, target, key)
		} else {
			data = rewriteCSS(data, target, key)
		}
		h.Set("Content-Length", strconv.Itoa(len(data)))
		w.WriteHeader(resp.StatusCode)
		_, _ = w.Write(data)
		return
	}
	if resp.ContentLength >= 0 && !resp.Uncompressed {
		h.Set("Content-Length", strconv.FormatInt(resp.ContentLength, 10))
	}
	w.WriteHeader(resp.StatusCode)
	if r.Method != http.MethodHead {
		_, _ = io.Copy(w, resp.Body)
	}
}

func proxyUsage(w http.ResponseWriter, host string) {
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	example := "http://" + host + "/p/<key>/https/www.biqug5.com/"
	io.WriteString(w, "通用反代 (gh-proxy 风格)\n\n"+
		"用法: /p/<key>/<scheme>/<host>/<path>?<query>\n"+
		"      省略 scheme 默认 https: /p/<key>/<host>/<path>\n\n"+
		"示例: "+example+"\n"+
		"      http://"+host+"/p/<key>/www.biqug5.com/sort/1/1/\n")
}

func parseProxyTarget(tail, rawQuery string) (*url.URL, error) {
	scheme := "https"
	for _, p := range []struct{ pre, sch string }{
		{"http://", "http"}, {"https://", "https"},
		{"http:/", "http"}, {"https:/", "https"},
		{"http/", "http"}, {"https/", "https"},
	} {
		if strings.HasPrefix(tail, p.pre) {
			scheme = p.sch
			tail = strings.TrimPrefix(tail[len(p.pre):], "/")
			break
		}
	}
	host := tail
	pathEsc := "/"
	if i := strings.IndexByte(tail, '/'); i >= 0 {
		host, pathEsc = tail[:i], tail[i:]
	}
	if host == "" {
		return nil, errors.New("empty host")
	}
	if strings.ContainsAny(host, "@\\ \t\r\n") {
		return nil, errors.New("invalid host")
	}
	raw := scheme + "://" + host + pathEsc
	if rawQuery != "" {
		raw += "?" + rawQuery
	}
	u, err := url.Parse(raw)
	if err != nil {
		return nil, err
	}
	if u.Scheme != "http" && u.Scheme != "https" {
		return nil, errors.New("invalid scheme")
	}
	return u, nil
}

func validateTargetHost(u *url.URL) error {
	h := strings.ToLower(u.Hostname())
	if h == "" || h == "localhost" || strings.HasSuffix(h, ".local") || strings.HasSuffix(h, ".internal") || strings.HasSuffix(h, ".localhost") {
		return errors.New("host not allowed")
	}
	if ip := net.ParseIP(h); ip != nil {
		if isBlockedIP(ip) {
			return errors.New("ip not allowed")
		}
		return nil
	}
	ips, err := net.LookupIP(h)
	if err != nil {
		return err
	}
	if len(ips) == 0 {
		return errors.New("no dns record")
	}
	for _, ip := range ips {
		if isBlockedIP(ip) {
			return errors.New("resolved ip not allowed")
		}
	}
	return nil
}

func isBlockedIP(ip net.IP) bool {
	if ip == nil {
		return true
	}
	if v4 := ip.To4(); v4 != nil {
		if v4[0] == 0 || v4[0] == 10 || v4[0] == 127 || v4[0] >= 224 {
			return true
		}
		if v4[0] == 169 && v4[1] == 254 {
			return true
		}
		if v4[0] == 172 && v4[1] >= 16 && v4[1] <= 31 {
			return true
		}
		if v4[0] == 192 && v4[1] == 168 {
			return true
		}
		if v4[0] == 100 && v4[1] >= 64 && v4[1] <= 127 {
			return true
		}
		if v4[0] == 192 && v4[1] == 0 && (v4[2] == 0 || v4[2] == 2) {
			return true
		}
		if v4[0] == 198 && (v4[1] == 18 || v4[1] == 19) {
			return true
		}
		return false
	}
	return ip.IsLoopback() || ip.IsPrivate() || ip.IsLinkLocalUnicast() || ip.IsLinkLocalMulticast() ||
		ip.IsMulticast() || ip.IsUnspecified() || ip.IsInterfaceLocalMulticast()
}

func makeProxyPath(key string, u *url.URL) string {
	p := u.EscapedPath()
	if p == "" {
		p = "/"
	}
	out := "/p/" + key + "/" + u.Scheme + "/" + u.Host + p
	if u.RawQuery != "" {
		out += "?" + u.RawQuery
	}
	return out
}

func proxyRefToTarget(ref, key string) string {
	pre := "/p/" + key + "/"
	if !strings.HasPrefix(ref, pre) {
		return ""
	}
	u, err := parseProxyTarget(strings.TrimPrefix(ref, pre), "")
	if err != nil {
		return ""
	}
	return u.String()
}

func proxyRewriteURL(base *url.URL, key, raw string, css bool) string {
	s := strings.TrimSpace(raw)
	if s == "" {
		return raw
	}
	low := strings.ToLower(s)
	for _, p := range []string{"#", "javascript:", "data:", "mailto:", "tel:", "about:", "blob:", "vbscript:"} {
		if strings.HasPrefix(low, p) {
			return raw
		}
	}
	if !css {
		s = html.UnescapeString(s)
	}
	u, err := base.Parse(s)
	if err != nil || u.Host == "" || (u.Scheme != "http" && u.Scheme != "https") {
		return raw
	}
	out := makeProxyPath(key, u)
	if !css {
		out = html.EscapeString(out)
	}
	return out
}

// 属性改写：匹配 attr="v" / attr='v' / attr=v
var reProxyAttr = regexp.MustCompile("(?i)\\b(href|src|action|poster|data-src|data-original|data-cover|data-url)\\s*=\\s*(\"([^\"]*)\"|'([^']*)')")
var reProxySrcset = regexp.MustCompile("(?i)\\b(srcset)\\s*=\\s*(\"([^\"]*)\"|'([^']*)')")
var reProxyCSSURL = regexp.MustCompile("(?i)url\\(\\s*(\"([^\"]*)\"|'([^']*)'|([^)'\"\\s]+))\\s*\\)")

func rewriteHTML(data []byte, base *url.URL, key string) []byte {
	data = rewriteAttrMatches(data, reProxyAttr, func(attr, val string) string {
		if strings.EqualFold(attr, "srcset") {
			return rewriteSrcset(val, base, key)
		}
		return proxyRewriteURL(base, key, val, false)
	})
	data = rewriteAttrMatches(data, reProxySrcset, func(attr, val string) string {
		return rewriteSrcset(val, base, key)
	})
	data = rewriteCSSFunc(data, base, key)
	return data
}

func rewriteCSS(data []byte, base *url.URL, key string) []byte {
	return rewriteCSSFunc(data, base, key)
}

func rewriteSrcset(val string, base *url.URL, key string) string {
	parts := strings.Split(val, ",")
	for i, p := range parts {
		p = strings.TrimSpace(p)
		if p == "" {
			continue
		}
		fields := strings.Fields(p)
		u := proxyRewriteURL(base, key, fields[0], false)
		if len(fields) > 1 {
			parts[i] = u + " " + strings.Join(fields[1:], " ")
		} else {
			parts[i] = u
		}
	}
	return strings.Join(parts, ", ")
}

func rewriteAttrMatches(data []byte, re *regexp.Regexp, fn func(attr, val string) string) []byte {
	idx := re.FindAllSubmatchIndex(data, -1)
	if len(idx) == 0 {
		return data
	}
	var out bytes.Buffer
	last := 0
	for _, m := range idx {
		attr := string(data[m[2]:m[3]])
		var vstart, vend int
		if m[6] >= 0 {
			vstart, vend = m[6], m[7]
		} else if m[8] >= 0 {
			vstart, vend = m[8], m[9]
		} else if m[4] >= 0 && m[5] > m[4]+1 {
			vstart, vend = m[4]+1, m[5]-1
		} else {
			out.Write(data[last:m[1]])
			last = m[1]
			continue
		}
		val := string(data[vstart:vend])
		newVal := fn(attr, val)
		out.Write(data[last:m[0]])
		out.Write(data[m[0]:m[4]])
		out.WriteByte(data[m[4]])
		out.WriteString(newVal)
		out.WriteByte(data[m[5]-1])
		last = m[1]
	}
	out.Write(data[last:])
	return out.Bytes()
}

func rewriteCSSFunc(data []byte, base *url.URL, key string) []byte {
	idx := reProxyCSSURL.FindAllSubmatchIndex(data, -1)
	if len(idx) == 0 {
		return data
	}
	var out bytes.Buffer
	last := 0
	for _, m := range idx {
		var vstart, vend int
		quote := byte(0)
		switch {
		case m[4] >= 0: // "(...)" 双引号内容 (group 2)
			quote = '"'
			vstart, vend = m[4], m[5]
		case m[6] >= 0: // '(...)' 单引号内容 (group 3)
			quote = '\''
			vstart, vend = m[6], m[7]
		case m[8] >= 0: // bare 内容 (group 4)
			vstart, vend = m[8], m[9]
		}
		if vend <= vstart {
			out.Write(data[last:m[1]])
			last = m[1]
			continue
		}
		val := string(data[vstart:vend])
		newVal := proxyRewriteURL(base, key, val, true)
		out.Write(data[last:m[0]])
		out.WriteString("url(")
		if quote != 0 {
			out.WriteByte(quote)
			out.WriteString(newVal)
			out.WriteByte(quote)
		} else {
			out.WriteString(newVal)
		}
		out.WriteByte(')')
		last = m[1]
	}
	out.Write(data[last:])
	return out.Bytes()
}
