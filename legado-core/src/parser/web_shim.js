(function () {
  var g = globalThis;
  if (g.__webShimInstalled) return;

  var S = function (v) { return v === undefined || v === null ? '' : String(v); };
  function makeError(name, message) {
    var e = new Error(message || name);
    e.name = name;
    return e;
  }
  function hasOwn(obj, key) { return Object.prototype.hasOwnProperty.call(obj, key); }
  function iteratorFor(list, mapper) {
    var i = 0;
    var it = {
      next: function () {
        if (i >= list.length) return { done: true, value: undefined };
        var item = list[i++];
        return { done: false, value: mapper ? mapper(item) : item };
      }
    };
    if (typeof Symbol === 'function' && Symbol.iterator) it[Symbol.iterator] = function () { return it; };
    return it;
  }

  // ---------- base64 ----------
  var B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  function btoaImpl(input) {
    var s = S(input);
    var out = '';
    for (var i = 0; i < s.length; i += 3) {
      var b0 = s.charCodeAt(i) & 255;
      var has1 = i + 1 < s.length;
      var has2 = i + 2 < s.length;
      var b1 = has1 ? s.charCodeAt(i + 1) & 255 : 0;
      var b2 = has2 ? s.charCodeAt(i + 2) & 255 : 0;
      out += B64.charAt(b0 >> 2) + B64.charAt(((b0 & 3) << 4) | (b1 >> 4));
      out += has1 ? B64.charAt(((b1 & 15) << 2) | (b2 >> 6)) : '=';
      out += has2 ? B64.charAt(b2 & 63) : '=';
    }
    return out;
  }
  function atobImpl(input) {
    var s = S(input).replace(/\s+/g, '').replace(/-/g, '+').replace(/_/g, '/').replace(/=+$/, '');
    var out = '';
    for (var i = 0; i < s.length; i += 4) {
      var c0 = B64.indexOf(s.charAt(i));
      var c1 = B64.indexOf(s.charAt(i + 1));
      var c2 = i + 2 < s.length ? B64.indexOf(s.charAt(i + 2)) : -1;
      var c3 = i + 3 < s.length ? B64.indexOf(s.charAt(i + 3)) : -1;
      if (c0 < 0 || c1 < 0) throw makeError('InvalidCharacterError', 'Invalid character');
      out += String.fromCharCode((c0 << 2) | (c1 >> 4));
      if (c2 >= 0) out += String.fromCharCode(((c1 & 15) << 4) | (c2 >> 2));
      if (c2 >= 0 && c3 >= 0) out += String.fromCharCode(((c2 & 3) << 6) | c3);
    }
    return out;
  }
  g.btoa = btoaImpl;
  g.atob = atobImpl;

  // ---------- UTF-8 / bytes ----------
  function utf8Encode(str) {
    var s = S(str);
    var out = [];
    for (var i = 0; i < s.length; i++) {
      var code = s.charCodeAt(i);
      if (code >= 0xD800 && code <= 0xDBFF && i + 1 < s.length) {
        var next = s.charCodeAt(i + 1);
        if (next >= 0xDC00 && next <= 0xDFFF) {
          code = 0x10000 + ((code - 0xD800) << 10) + (next - 0xDC00);
          i++;
        }
      }
      if (code < 0x80) out.push(code);
      else if (code < 0x800) out.push(0xC0 | (code >> 6), 0x80 | (code & 63));
      else if (code < 0x10000) out.push(0xE0 | (code >> 12), 0x80 | ((code >> 6) & 63), 0x80 | (code & 63));
      else out.push(0xF0 | (code >> 18), 0x80 | ((code >> 12) & 63), 0x80 | ((code >> 6) & 63), 0x80 | (code & 63));
    }
    return new Uint8Array(out);
  }
  function utf8Decode(bytes) {
    var out = '';
    var i = 0;
    var len = bytes.length;
    while (i < len) {
      var b = bytes[i++];
      if (b < 0x80) {
        out += String.fromCharCode(b);
      } else if (b >= 0xC0 && b < 0xE0 && i < len) {
        out += String.fromCharCode(((b & 31) << 6) | (bytes[i++] & 63));
      } else if (b >= 0xE0 && b < 0xF0 && i + 1 < len) {
        var b1 = bytes[i++];
        var b2 = bytes[i++];
        out += String.fromCharCode(((b & 15) << 12) | ((b1 & 63) << 6) | (b2 & 63));
      } else if (b >= 0xF0 && i + 2 < len) {
        var c1 = bytes[i++];
        var c2 = bytes[i++];
        var c3 = bytes[i++];
        var cp = ((b & 7) << 18) | ((c1 & 63) << 12) | ((c2 & 63) << 6) | (c3 & 63);
        cp -= 0x10000;
        out += String.fromCharCode(0xD800 + (cp >> 10), 0xDC00 + (cp & 1023));
      } else {
        out += '\uFFFD';
      }
    }
    return out;
  }
  function latin1FromBytes(bytes) {
    var out = '';
    for (var i = 0; i < bytes.length; i++) out += String.fromCharCode(bytes[i] & 255);
    return out;
  }
  function bytesFromLatin1(str) {
    var s = S(str);
    var out = new Uint8Array(s.length);
    for (var i = 0; i < s.length; i++) out[i] = s.charCodeAt(i) & 255;
    return out;
  }
  function isBinary(v) {
    return v instanceof ArrayBuffer || (typeof ArrayBuffer !== 'undefined' && ArrayBuffer.isView && ArrayBuffer.isView(v));
  }
  function toBytes(input) {
    if (input === undefined || input === null) return new Uint8Array(0);
    if (input instanceof Uint8Array) return input;
    if (input instanceof ArrayBuffer) return new Uint8Array(input);
    if (ArrayBuffer.isView && ArrayBuffer.isView(input)) return new Uint8Array(input.buffer, input.byteOffset || 0, input.byteLength);
    if (input instanceof Blob) return input.__bytes();
    if (typeof input === 'string') return utf8Encode(input);
    if (typeof input.length === 'number') {
      var arr = new Uint8Array(input.length);
      for (var i = 0; i < input.length; i++) arr[i] = Number(input[i]) & 255;
      return arr;
    }
    return utf8Encode(S(input));
  }

  // ---------- TextEncoder / TextDecoder ----------
  function TextEncoder() { this.encoding = 'utf-8'; }
  TextEncoder.prototype.encode = function (input) { return utf8Encode(input === undefined || input === null ? '' : input); };
  TextEncoder.prototype.encodeInto = function (source, dest) {
    var bytes = utf8Encode(source === undefined || source === null ? '' : source);
    var written = Math.min(bytes.length, dest.length);
    for (var i = 0; i < written; i++) dest[i] = bytes[i];
    return { read: S(source).length, written: written };
  };
  if (!g.TextEncoder) g.TextEncoder = TextEncoder;

  function normalizeEncoding(label) {
    var l = S(label).trim().toLowerCase();
    if (!l) return 'utf-8';
    if (l === 'utf8' || l === 'utf-8' || l === 'unicode-1-1-utf-8') return 'utf-8';
    if (l === 'gb2312' || l === 'gbk' || l === 'x-gbk') return 'gbk';
    if (l === 'latin1' || l === 'iso-8859-1' || l === 'iso8859-1' || l === 'windows-1252') return 'windows-1252';
    return l;
  }
  function TextDecoder(label, options) {
    this.encoding = normalizeEncoding(label);
    this.fatal = !!(options && options.fatal);
    this.ignoreBOM = !!(options && options.ignoreBOM);
  }
  TextDecoder.prototype.decode = function (input) {
    if (input === undefined || input === null) return '';
    var bytes = toBytes(input);
    var enc = this.encoding;
    if (enc === 'utf-8') {
      var text = utf8Decode(bytes);
      if (!this.ignoreBOM && text.charCodeAt(0) === 0xFEFF) text = text.slice(1);
      return text;
    }
    if (enc === 'windows-1252') return latin1FromBytes(bytes);
    try {
      var res = __binary('decode', JSON.stringify({ charset: enc, data: Array.prototype.slice.call(bytes) }));
      var parsed = JSON.parse(S(res));
      if (parsed && typeof parsed.value === 'string') return parsed.value;
    } catch (e) {}
    return utf8Decode(bytes);
  };
  if (!g.TextDecoder) g.TextDecoder = TextDecoder;

  // ---------- URLSearchParams ----------
  function decodeQueryPart(s) {
    var text = S(s).replace(/\+/g, ' ');
    try { return decodeURIComponent(text); } catch (e) { return text; }
  }
  function encodeQueryPart(s) {
    var text = encodeURIComponent(S(s));
    return text.replace(/[!'()~]/g, function (c) {
      return '%' + c.charCodeAt(0).toString(16).toUpperCase();
    }).replace(/%20/g, '+');
  }
  function URLSearchParams(init) {
    this.__list = [];
    if (init === undefined || init === null) return;
    if (typeof init === 'string') {
      var raw = init.charAt(0) === '?' ? init.slice(1) : init;
      if (!raw) return;
      var parts = raw.split('&');
      for (var i = 0; i < parts.length; i++) {
        var part = parts[i];
        if (!part) continue;
        var eq = part.indexOf('=');
        var name = eq >= 0 ? part.slice(0, eq) : part;
        var value = eq >= 0 ? part.slice(eq + 1) : '';
        this.__list.push([decodeQueryPart(name), decodeQueryPart(value)]);
      }
    } else if (init instanceof URLSearchParams) {
      for (var j = 0; j < init.__list.length; j++) this.__list.push([init.__list[j][0], init.__list[j][1]]);
    } else if (Array.isArray(init)) {
      for (var k = 0; k < init.length; k++) this.append(init[k][0], init[k][1]);
    } else if (typeof init === 'object') {
      var keys = Object.keys(init);
      for (var m = 0; m < keys.length; m++) this.append(keys[m], init[keys[m]]);
    }
  }
  URLSearchParams.prototype.__notify = function () { if (typeof this.__onChange === 'function') this.__onChange(this); };
  URLSearchParams.prototype.append = function (name, value) { this.__list.push([S(name), S(value)]); this.__notify(); };
  URLSearchParams.prototype.delete = function (name) {
    var key = S(name);
    var out = [];
    for (var i = 0; i < this.__list.length; i++) if (this.__list[i][0] !== key) out.push(this.__list[i]);
    this.__list = out;
    this.__notify();
  };
  URLSearchParams.prototype.get = function (name) {
    var key = S(name);
    for (var i = 0; i < this.__list.length; i++) if (this.__list[i][0] === key) return this.__list[i][1];
    return null;
  };
  URLSearchParams.prototype.getAll = function (name) {
    var key = S(name);
    var out = [];
    for (var i = 0; i < this.__list.length; i++) if (this.__list[i][0] === key) out.push(this.__list[i][1]);
    return out;
  };
  URLSearchParams.prototype.has = function (name) {
    var key = S(name);
    for (var i = 0; i < this.__list.length; i++) if (this.__list[i][0] === key) return true;
    return false;
  };
  URLSearchParams.prototype.set = function (name, value) {
    var key = S(name);
    var val = S(value);
    var out = [];
    var done = false;
    for (var i = 0; i < this.__list.length; i++) {
      if (this.__list[i][0] === key) {
        if (!done) { out.push([key, val]); done = true; }
      } else out.push(this.__list[i]);
    }
    if (!done) out.push([key, val]);
    this.__list = out;
    this.__notify();
  };
  URLSearchParams.prototype.sort = function () {
    this.__list.sort(function (a, b) { return a[0] < b[0] ? -1 : (a[0] > b[0] ? 1 : 0); });
    this.__notify();
  };
  URLSearchParams.prototype.toString = function () {
    var out = [];
    for (var i = 0; i < this.__list.length; i++) out.push(encodeQueryPart(this.__list[i][0]) + '=' + encodeQueryPart(this.__list[i][1]));
    return out.join('&');
  };
  URLSearchParams.prototype.forEach = function (fn, thisArg) {
    for (var i = 0; i < this.__list.length; i++) fn.call(thisArg, this.__list[i][1], this.__list[i][0], this);
  };
  URLSearchParams.prototype.entries = function () {
    var list = this.__list;
    return iteratorFor(list, function (pair) { return [pair[0], pair[1]]; });
  };
  URLSearchParams.prototype.keys = function () {
    var list = this.__list;
    return iteratorFor(list, function (pair) { return pair[0]; });
  };
  URLSearchParams.prototype.values = function () {
    var list = this.__list;
    return iteratorFor(list, function (pair) { return pair[1]; });
  };
  if (typeof Symbol === 'function' && Symbol.iterator) {
    URLSearchParams.prototype[Symbol.iterator] = function () { return this.entries(); };
  }
  Object.defineProperty(URLSearchParams.prototype, 'size', { get: function () { return this.__list.length; } });
  g.URLSearchParams = URLSearchParams;

  // ---------- URL ----------
  function parseUrlParts(input, base) {
    var raw = S(__url_parse(S(input), base === undefined || base === null ? '' : S(base)));
    var parsed = null;
    try { parsed = JSON.parse(raw); } catch (e) { parsed = null; }
    if (!parsed || parsed.error) return null;
    return parsed;
  }
  function bindUrlParams(url, search) {
    if (!url.__params) {
      url.__params = new URLSearchParams(search);
      url.__params.__onChange = function () {
        var text = url.__params.toString();
        url.__parts.search = text ? '?' + text : '';
        url.__rebuild();
      };
    } else {
      var parsed = new URLSearchParams(search);
      url.__params.__list = parsed.__list;
    }
  }
  function URL(input, base) {
    var parsed = parseUrlParts(input, base);
    if (!parsed) throw new TypeError('Invalid URL: ' + S(input));
    this.__parts = parsed;
    this.__params = null;
    bindUrlParams(this, parsed.search);
  }
  URL.prototype.__rebuild = function () {
    var p = this.__parts;
    var special = p.host || /^(https?|wss?|ftp|file):$/i.test(p.protocol);
    var out;
    if (special) {
      var auth = '';
      if (p.username || p.password) auth = S(p.username) + (p.password ? ':' + S(p.password) : '') + '@';
      var path = S(p.pathname) || '/';
      if (path.charAt(0) !== '/') path = '/' + path;
      out = S(p.protocol) + '//' + auth + S(p.host) + path + S(p.search) + S(p.hash);
    } else {
      var base = S(p.href);
      var hi = base.indexOf('#');
      if (hi >= 0) base = base.slice(0, hi);
      var qi = base.indexOf('?');
      if (qi >= 0) base = base.slice(0, qi);
      out = base + S(p.search) + S(p.hash);
    }
    p.href = out;
    return out;
  };
  URL.prototype.__reset = function (href) {
    var parsed = parseUrlParts(href, '');
    if (!parsed) throw new TypeError('Invalid URL: ' + S(href));
    this.__parts = parsed;
    bindUrlParams(this, parsed.search);
  };
  function defineUrlProp(name) {
    Object.defineProperty(URL.prototype, name, {
      get: function () { return S(this.__parts[name]); },
      set: function (value) {
        if (name === 'href') { this.__reset(value); return; }
        if (name === 'search') {
          var v = S(value);
          if (v && v.charAt(0) !== '?') v = '?' + v;
          this.__parts.search = v === '?' ? '' : v;
          bindUrlParams(this, this.__parts.search);
          this.__rebuild();
          return;
        }
        if (name === 'hash') {
          var h = S(value);
          if (h && h.charAt(0) !== '#') h = '#' + h;
          this.__parts.hash = h === '#' ? '' : h;
          this.__rebuild();
          return;
        }
        if (name === 'pathname') {
          this.__parts.pathname = S(value);
          this.__rebuild();
          return;
        }
        if (name === 'host') {
          var host = S(value);
          this.__parts.host = host;
          var ci = host.lastIndexOf(':');
          if (ci > 0) {
            this.__parts.hostname = host.slice(0, ci);
            this.__parts.port = host.slice(ci + 1);
          } else {
            this.__parts.hostname = host;
            this.__parts.port = '';
          }
          this.__rebuild();
          return;
        }
        if (name === 'hostname') {
          this.__parts.hostname = S(value);
          this.__parts.host = this.__parts.hostname + (this.__parts.port ? ':' + this.__parts.port : '');
          this.__rebuild();
          return;
        }
        if (name === 'port') {
          this.__parts.port = S(value);
          this.__parts.host = this.__parts.hostname + (this.__parts.port ? ':' + this.__parts.port : '');
          this.__rebuild();
          return;
        }
        if (name === 'protocol') {
          var pr = S(value);
          if (pr && pr.charAt(pr.length - 1) !== ':') pr += ':';
          this.__parts.protocol = pr;
          this.__rebuild();
          return;
        }
        if (name === 'username') { this.__parts.username = S(value); this.__rebuild(); return; }
        if (name === 'password') { this.__parts.password = S(value); this.__rebuild(); return; }
      }
    });
  }
  ['href', 'origin', 'protocol', 'username', 'password', 'host', 'hostname', 'port', 'pathname', 'search', 'hash'].forEach(defineUrlProp);
  Object.defineProperty(URL.prototype, 'searchParams', { get: function () { return this.__params; } });
  URL.prototype.toString = function () { return S(this.__parts.href); };
  URL.prototype.toJSON = function () { return S(this.__parts.href); };
  URL.canParse = function (input, base) { return parseUrlParts(input, base) !== null; };
  g.URL = URL;

  // ---------- Headers ----------
  function Headers(init) {
    this.__map = {};
    if (init === undefined || init === null) return;
    if (init instanceof Headers) {
      init.forEach(function (value, key) { this.append(key, value); }, this);
    } else if (Array.isArray(init)) {
      for (var i = 0; i < init.length; i++) this.append(init[i][0], init[i][1]);
    } else if (typeof init === 'object') {
      var keys = Object.keys(init);
      for (var j = 0; j < keys.length; j++) this.append(keys[j], init[keys[j]]);
    }
  }
  Headers.prototype.append = function (name, value) {
    var key = S(name).toLowerCase();
    var val = S(value);
    if (this.__map[key]) this.__map[key].value += ', ' + val;
    else this.__map[key] = { name: S(name), value: val };
  };
  Headers.prototype.delete = function (name) { delete this.__map[S(name).toLowerCase()]; };
  Headers.prototype.get = function (name) {
    var item = this.__map[S(name).toLowerCase()];
    return item ? item.value : null;
  };
  Headers.prototype.getAll = function (name) {
    var item = this.__map[S(name).toLowerCase()];
    return item ? item.value.split(', ') : [];
  };
  Headers.prototype.has = function (name) { return hasOwn(this.__map, S(name).toLowerCase()); };
  Headers.prototype.set = function (name, value) { this.__map[S(name).toLowerCase()] = { name: S(name), value: S(value) }; };
  Headers.prototype.forEach = function (fn, thisArg) {
    var keys = Object.keys(this.__map);
    for (var i = 0; i < keys.length; i++) {
      var item = this.__map[keys[i]];
      fn.call(thisArg, item.value, item.name, this);
    }
  };
  Headers.prototype.entries = function () {
    var keys = Object.keys(this.__map);
    var self = this;
    var list = [];
    for (var i = 0; i < keys.length; i++) list.push([this.__map[keys[i]].name, this.__map[keys[i]].value]);
    return iteratorFor(list);
  };
  Headers.prototype.keys = function () {
    var keys = Object.keys(this.__map);
    var list = [];
    for (var i = 0; i < keys.length; i++) list.push(this.__map[keys[i]].name);
    return iteratorFor(list);
  };
  Headers.prototype.values = function () {
    var keys = Object.keys(this.__map);
    var list = [];
    for (var i = 0; i < keys.length; i++) list.push(this.__map[keys[i]].value);
    return iteratorFor(list);
  };
  if (typeof Symbol === 'function' && Symbol.iterator) {
    Headers.prototype[Symbol.iterator] = function () { return this.entries(); };
  }
  Headers.prototype.__toObject = function () {
    var out = {};
    var keys = Object.keys(this.__map);
    for (var i = 0; i < keys.length; i++) out[this.__map[keys[i]].name] = this.__map[keys[i]].value;
    return out;
  };
  g.Headers = Headers;

  // ---------- Blob ----------
  function Blob(parts, options) {
    parts = parts || [];
    this.type = options && options.type ? S(options.type).toLowerCase() : '';
    var chunks = [];
    var total = 0;
    for (var i = 0; i < parts.length; i++) {
      var bytes = toBytes(parts[i]);
      chunks.push(bytes);
      total += bytes.length;
    }
    var data = new Uint8Array(total);
    var offset = 0;
    for (var j = 0; j < chunks.length; j++) {
      data.set(chunks[j], offset);
      offset += chunks[j].length;
    }
    this.__data = data;
    this.size = data.length;
  }
  Blob.prototype.__bytes = function () { return this.__data; };
  Blob.prototype.text = function () { return syncThen(utf8Decode(this.__data)); };
  Blob.prototype.arrayBuffer = function () {
    var buf = new ArrayBuffer(this.__data.length);
    new Uint8Array(buf).set(this.__data);
    return syncThen(buf);
  };
  Blob.prototype.slice = function (start, end, type) {
    var s = start === undefined ? 0 : Number(start);
    var e = end === undefined ? this.size : Number(end);
    if (s < 0) s = Math.max(this.size + s, 0);
    if (e < 0) e = Math.max(this.size + e, 0);
    s = Math.min(s, this.size);
    e = Math.min(e, this.size);
    return new Blob([this.__data.subarray(s, e)], { type: type || this.type });
  };
  Blob.prototype.stream = function () { return null; };
  g.Blob = g.Blob || Blob;

  // ---------- FormData ----------
  function escapeQuoted(text) {
    return S(text).replace(/"/g, '%22').replace(/\r/g, '%0D').replace(/\n/g, '%0A');
  }
  function FormData() { this.__list = []; }
  FormData.prototype.append = function (name, value, filename) {
    this.__list.push({ name: S(name), value: value, filename: filename === undefined ? null : S(filename) });
  };
  FormData.prototype.set = function (name, value, filename) {
    var key = S(name);
    var out = [];
    var done = false;
    var entry = { name: key, value: value, filename: filename === undefined ? null : S(filename) };
    for (var i = 0; i < this.__list.length; i++) {
      if (this.__list[i].name === key) {
        if (!done) { out.push(entry); done = true; }
      } else out.push(this.__list[i]);
    }
    if (!done) out.push(entry);
    this.__list = out;
  };
  FormData.prototype.delete = function (name) {
    var key = S(name);
    var out = [];
    for (var i = 0; i < this.__list.length; i++) if (this.__list[i].name !== key) out.push(this.__list[i]);
    this.__list = out;
  };
  FormData.prototype.get = function (name) {
    var key = S(name);
    for (var i = 0; i < this.__list.length; i++) if (this.__list[i].name === key) return this.__list[i].value;
    return null;
  };
  FormData.prototype.getAll = function (name) {
    var key = S(name);
    var out = [];
    for (var i = 0; i < this.__list.length; i++) if (this.__list[i].name === key) out.push(this.__list[i].value);
    return out;
  };
  FormData.prototype.has = function (name) {
    var key = S(name);
    for (var i = 0; i < this.__list.length; i++) if (this.__list[i].name === key) return true;
    return false;
  };
  FormData.prototype.forEach = function (fn, thisArg) {
    for (var i = 0; i < this.__list.length; i++) fn.call(thisArg, this.__list[i].value, this.__list[i].name, this);
  };
  FormData.prototype.entries = function () {
    var list = this.__list;
    return iteratorFor(list, function (item) { return [item.name, item.value]; });
  };
  FormData.prototype.keys = function () {
    var list = this.__list;
    return iteratorFor(list, function (item) { return item.name; });
  };
  FormData.prototype.values = function () {
    var list = this.__list;
    return iteratorFor(list, function (item) { return item.value; });
  };
  if (typeof Symbol === 'function' && Symbol.iterator) {
    FormData.prototype[Symbol.iterator] = function () { return this.entries(); };
  }
  FormData.prototype.__encode = function () {
    var boundary = '----LegadoFormBoundary' + Date.now().toString(16) + Math.random().toString(16).slice(2);
    var chunks = [];
    for (var i = 0; i < this.__list.length; i++) {
      var item = this.__list[i];
      chunks.push('--' + boundary + '\r\n');
      if (item.value instanceof Blob) {
        var filename = item.filename || 'blob';
        chunks.push('Content-Disposition: form-data; name="' + escapeQuoted(item.name) + '"; filename="' + escapeQuoted(filename) + '"\r\n');
        chunks.push('Content-Type: ' + (item.value.type || 'application/octet-stream') + '\r\n\r\n');
        chunks.push(latin1FromBytes(item.value.__data));
      } else {
        chunks.push('Content-Disposition: form-data; name="' + escapeQuoted(item.name) + '"\r\n\r\n');
        chunks.push(latin1FromBytes(utf8Encode(S(item.value))));
      }
      chunks.push('\r\n');
    }
    chunks.push('--' + boundary + '--\r\n');
    return { contentType: 'multipart/form-data; boundary=' + boundary, body: chunks.join('') };
  };
  g.FormData = g.FormData || FormData;

  // ---------- AbortController ----------
  function AbortSignal() {
    this.aborted = false;
    this.reason = undefined;
    this.onabort = null;
    this.__listeners = {};
  }
  AbortSignal.prototype.addEventListener = function (type, listener) {
    if (typeof listener !== 'function') return;
    var key = S(type);
    (this.__listeners[key] = this.__listeners[key] || []).push(listener);
  };
  AbortSignal.prototype.removeEventListener = function (type, listener) {
    var list = this.__listeners[S(type)];
    if (!list) return;
    for (var i = list.length - 1; i >= 0; i--) if (list[i] === listener) list.splice(i, 1);
  };
  AbortSignal.prototype.__fire = function (type) {
    var event = { type: type, target: this };
    if (typeof this['on' + type] === 'function') {
      try { this['on' + type](event); } catch (e) {}
    }
    var list = this.__listeners[type];
    if (list) {
      for (var i = 0; i < list.length; i++) {
        try { list[i].call(this, event); } catch (e2) {}
      }
    }
  };
  function AbortController() { this.signal = new AbortSignal(); }
  AbortController.prototype.abort = function (reason) {
    if (this.signal.aborted) return;
    this.signal.aborted = true;
    this.signal.reason = reason === undefined ? makeError('AbortError', 'The operation was aborted.') : reason;
    this.signal.__fire('abort');
  };
  g.AbortController = g.AbortController || AbortController;
  g.AbortSignal = g.AbortSignal || AbortSignal;

  // ---------- syncThen (Promise-like) ----------
  function syncThen(value, rejected) {
    var p = {
      then: function (onFulfilled, onRejected) {
        try {
          if (rejected) {
            if (typeof onRejected === 'function') {
              var recovered = onRejected(value);
              return recovered && typeof recovered.then === 'function' ? recovered : syncThen(recovered);
            }
            return syncThen(value, true);
          }
          var result = typeof onFulfilled === 'function' ? onFulfilled(value) : value;
          return result && typeof result.then === 'function' ? result : syncThen(result);
        } catch (e) {
          return syncThen(e, true);
        }
      },
      catch: function (onRejected) {
        if (!rejected) return p;
        try {
          var result = typeof onRejected === 'function' ? onRejected(value) : undefined;
          return result && typeof result.then === 'function' ? result : syncThen(result);
        } catch (e) {
          return syncThen(e, true);
        }
      },
      finally: function (fn) {
        try { if (typeof fn === 'function') fn(); } catch (e) {}
        return p;
      },
      __rejected: !!rejected,
      __value: value
    };
    return p;
  }

  // ---------- Request / Response ----------
  function Request(input, init) {
    init = init || {};
    if (input instanceof Request) {
      this.url = input.url;
      this.method = input.method;
      this.headers = new Headers(input.headers);
      this.body = input.body;
      this.signal = input.signal;
      this.credentials = input.credentials;
      this.redirect = input.redirect;
      this.mode = input.mode;
      this.cache = input.cache;
    } else {
      this.url = S(input);
      this.method = 'GET';
      this.headers = new Headers();
      this.body = null;
      this.signal = null;
      this.credentials = 'same-origin';
      this.redirect = 'follow';
      this.mode = 'cors';
      this.cache = 'default';
    }
    if (init.method !== undefined) this.method = S(init.method).toUpperCase();
    if (init.headers !== undefined) this.headers = new Headers(init.headers);
    if (init.body !== undefined) this.body = init.body;
    if (init.signal !== undefined) this.signal = init.signal;
    if (init.credentials !== undefined) this.credentials = S(init.credentials);
    if (init.redirect !== undefined) this.redirect = S(init.redirect);
  }
  Request.prototype.clone = function () {
    var copy = new Request(this.url);
    copy.method = this.method;
    copy.headers = new Headers(this.headers);
    copy.body = this.body;
    copy.signal = this.signal;
    copy.credentials = this.credentials;
    copy.redirect = this.redirect;
    return copy;
  };
  g.Request = g.Request || Request;

  function Response(body, init) {
    init = init || {};
    this.status = init.status === undefined ? 200 : Number(init.status);
    this.statusText = S(init.statusText);
    this.headers = init.headers ? new Headers(init.headers) : new Headers();
    this.url = S(init.url);
    this.redirected = !!init.redirected;
    this.type = init.type || 'default';
    this.ok = this.status >= 200 && this.status < 300;
    this.bodyUsed = false;
    this.__text = null;
    this.__raw = null;
    this.__bytesData = null;
    if (body !== undefined && body !== null) {
      if (body instanceof Blob) {
        this.__bytesData = body.__bytes();
        this.__text = utf8Decode(this.__bytesData);
      } else if (isBinary(body)) {
        this.__bytesData = toBytes(body);
      } else if (body instanceof URLSearchParams) {
        this.__text = body.toString();
      } else if (body instanceof FormData) {
        var enc = body.__encode();
        this.__text = enc.body;
        if (!this.headers.has('content-type')) this.headers.set('content-type', enc.contentType);
      } else {
        this.__text = S(body);
      }
    }
  }
  Response.prototype.__bytes = function () {
    if (this.__bytesData) return this.__bytesData;
    if (this.__raw !== null && this.__raw !== undefined) {
      this.__bytesData = bytesFromLatin1(this.__raw);
      return this.__bytesData;
    }
    this.__bytesData = utf8Encode(this.__text === null || this.__text === undefined ? '' : this.__text);
    return this.__bytesData;
  };
  Response.prototype.text = function () {
    this.bodyUsed = true;
    return syncThen(this.__text === null || this.__text === undefined ? '' : this.__text);
  };
  Response.prototype.json = function () {
    this.bodyUsed = true;
    try { return syncThen(JSON.parse(this.__text)); } catch (e) { return syncThen(e, true); }
  };
  Response.prototype.arrayBuffer = function () {
    this.bodyUsed = true;
    var b = this.__bytes();
    var buf = new ArrayBuffer(b.length);
    new Uint8Array(buf).set(b);
    return syncThen(buf);
  };
  Response.prototype.blob = function () {
    this.bodyUsed = true;
    return syncThen(new Blob([this.__bytes()], { type: this.headers.get('content-type') || '' }));
  };
  Response.prototype.clone = function () {
    var copy = new Response(null, {
      status: this.status,
      statusText: this.statusText,
      headers: this.headers,
      url: this.url,
      redirected: this.redirected,
      type: this.type
    });
    copy.ok = this.ok;
    copy.__text = this.__text;
    copy.__raw = this.__raw;
    copy.__bytesData = this.__bytesData;
    return copy;
  };
  g.Response = g.Response || Response;

  // ---------- location / DOM ----------
  var locData = {};
  function refreshLoc() {
    var raw = S(g.__location_raw);
    try { locData = JSON.parse(raw) || {}; } catch (e) { locData = {}; }
  }
  function setLocHref(value) {
    var parsed = parseUrlParts(value, S(locData.href));
    if (parsed) locData = parsed;
  }
  var location = {
    get href() { return S(locData.href); },
    set href(v) { setLocHref(v); },
    get origin() { return S(locData.origin); },
    get protocol() { return S(locData.protocol); },
    get host() { return S(locData.host); },
    get hostname() { return S(locData.hostname); },
    get port() { return S(locData.port); },
    get pathname() { return S(locData.pathname); },
    get search() { return S(locData.search); },
    get hash() { return S(locData.hash); },
    get username() { return S(locData.username); },
    get password() { return S(locData.password); },
    assign: function (u) { setLocHref(u); },
    replace: function (u) { setLocHref(u); },
    reload: function () {},
    toString: function () { return S(locData.href); }
  };
  g.location = location;
  g.__refreshWebLocation = function () { refreshLoc(); };

  function parseList(raw) {
    try {
      var list = JSON.parse(S(raw));
      return Array.isArray(list) ? list : [];
    } catch (e) {
      return [];
    }
  }
  function wrapElement(snap, scope) {
    if (!snap) return null;
    var attrs = snap.attrs || {};
    var el = {
      nodeType: 1,
      tagName: S(snap.tag).toUpperCase(),
      nodeName: S(snap.tag).toUpperCase(),
      localName: S(snap.tag).toLowerCase(),
      id: S(snap.id),
      className: S(snap.className),
      textContent: S(snap.text),
      innerText: S(snap.text),
      innerHTML: S(snap.innerHTML),
      outerHTML: S(snap.outerHTML),
      style: {},
      dataset: {},
      children: [],
      childNodes: [],
      parentNode: null,
      parentElement: null,
      __scope: scope === null || scope === undefined ? S(snap.outerHTML) : S(scope)
    };
    el.getAttribute = function (name) {
      var key = S(name).toLowerCase();
      return hasOwn(attrs, key) ? attrs[key] : null;
    };
    el.setAttribute = function (name, value) { attrs[S(name).toLowerCase()] = S(value); };
    el.removeAttribute = function (name) { delete attrs[S(name).toLowerCase()]; };
    el.hasAttribute = function (name) { return hasOwn(attrs, S(name).toLowerCase()); };
    el.querySelector = function (selector) {
      var found = parseList(__web_dom_in(el.__scope, S(selector), false));
      return found.length ? wrapElement(found[0], null) : null;
    };
    el.querySelectorAll = function (selector) {
      return wrapElements(parseList(__web_dom_in(el.__scope, S(selector), true)));
    };
    el.getElementsByTagName = function (tag) {
      return wrapElements(parseList(__web_dom_in(el.__scope, S(tag), true)));
    };
    el.getElementsByClassName = function (name) {
      var classes = S(name).split(/\s+/).filter(function (item) { return item; });
      if (!classes.length) return [];
      return wrapElements(parseList(__web_dom_in(el.__scope, '.' + classes.join('.'), true)));
    };
    el.matches = function (selector) {
      try {
        var list = parseList(__web_dom(selector, true));
        for (var i = 0; i < list.length; i++) if (S(list[i].outerHTML) === S(el.outerHTML)) return true;
      } catch (e) {}
      return false;
    };
    el.closest = function (selector) {
      var node = el;
      var guard = 0;
      while (node && guard++ < 20) {
        if (node.matches && node.matches(selector)) return node;
        node = node.parentElement;
      }
      return null;
    };
    el.classList = {
      contains: function (name) { return (' ' + el.className + ' ').indexOf(' ' + S(name) + ' ') >= 0; },
      add: function (name) { if (!this.contains(name)) el.className = (el.className ? el.className + ' ' : '') + S(name); },
      remove: function (name) { el.className = (' ' + el.className + ' ').replace(' ' + S(name) + ' ', ' ').trim(); },
      toggle: function (name) { if (this.contains(name)) this.remove(name); else this.add(name); return this.contains(name); }
    };
    el.addEventListener = function () {};
    el.removeEventListener = function () {};
    el.appendChild = function (child) { return child; };
    el.removeChild = function (child) { return child; };
    el.remove = function () {};
    el.click = function () {};
    el.focus = function () {};
    el.blur = function () {};
    return el;
  }
  function wrapElements(snaps) {
    var out = [];
    for (var i = 0; i < snaps.length; i++) out.push(wrapElement(snaps[i], null));
    return out;
  }

  var document = {
    nodeType: 9,
    readyState: 'complete',
    compatMode: 'CSS1Compat',
    characterSet: 'UTF-8',
    charset: 'UTF-8',
    contentType: 'text/html',
    get cookie() { return S(cookie.getCookie(location.href)); },
    set cookie(value) {
      var raw = S(value);
      var sep = raw.indexOf('=');
      if (sep <= 0) return;
      var name = raw.slice(0, sep).trim();
      var val = raw.slice(sep + 1).split(';')[0].trim();
      try { cookie.setCookie(location.href, name + '=' + val); } catch (e) {}
    },
    get title() { try { return S(__web_title()); } catch (e) { return ''; } },
    get URL() { return location.href; },
    get documentURI() { return location.href; },
    get location() { return location; },
    get defaultView() { return g; },
    get documentElement() {
      var list = parseList(__web_dom('html', false));
      return list.length ? wrapElement(list[0], null) : null;
    },
    get head() {
      var list = parseList(__web_dom('head', false));
      return list.length ? wrapElement(list[0], null) : null;
    },
    get body() {
      var list = parseList(__web_dom('body', false));
      return list.length ? wrapElement(list[0], null) : null;
    },
    get scripts() { return wrapElements(parseList(__web_dom('script', true))); },
    get images() { return wrapElements(parseList(__web_dom('img', true))); },
    get links() { return wrapElements(parseList(__web_dom('a', true))); },
    getElementById: function (id) {
      var list = parseList(__web_by_id(S(id)));
      return list.length ? wrapElement(list[0], null) : null;
    },
    querySelector: function (selector) {
      var list = parseList(__web_dom(S(selector), false));
      return list.length ? wrapElement(list[0], null) : null;
    },
    querySelectorAll: function (selector) {
      return wrapElements(parseList(__web_dom(S(selector), true)));
    },
    getElementsByTagName: function (tag) {
      return wrapElements(parseList(__web_dom(S(tag), true)));
    },
    getElementsByClassName: function (name) {
      var classes = S(name).split(/\s+/).filter(function (item) { return item; });
      if (!classes.length) return [];
      return wrapElements(parseList(__web_dom('.' + classes.join('.'), true)));
    },
    getElementsByName: function (name) {
      return wrapElements(parseList(__web_dom('[name="' + S(name).replace(/"/g, '') + '"]', true)));
    },
    createElement: function (tag) {
      return wrapElement({ tag: S(tag), id: '', className: '', text: '', innerHTML: '', outerHTML: '<' + S(tag) + '></' + S(tag) + '>', attrs: {} }, null);
    },
    createTextNode: function (text) { return { nodeType: 3, textContent: S(text), nodeValue: S(text) }; },
    createDocumentFragment: function () {
      return { nodeType: 11, childNodes: [], appendChild: function (c) { this.childNodes.push(c); return c; } };
    },
    addEventListener: function () {},
    removeEventListener: function () {},
    dispatchEvent: function () { return true; },
    write: function () {},
    writeln: function () {},
    open: function () {},
    close: function () {},
    execCommand: function () { return false; }
  };
  g.document = document;

  // ---------- absoluteUrl / fetch ----------
  function absoluteUrl(url) {
    var text = S(url).trim();
    if (!text) return S(location.href);
    var base = S(location.href);
    var parsed = parseUrlParts(text, base);
    return parsed ? S(parsed.href) : text;
  }

  function responseFromHost(method, url, payload, headersObj, binary, follow) {
    var opts = JSON.stringify({ binary: !!binary, follow: follow !== false });
    var raw = S(__fetch_http(method, url, payload === undefined || payload === null ? '' : payload, JSON.stringify(headersObj), opts));
    var resp = {};
    try { resp = JSON.parse(raw) || {}; } catch (e) { resp = {}; }
    var h = new Headers();
    var srcHeaders = resp.headers || {};
    for (var key in srcHeaders) if (hasOwn(srcHeaders, key)) h.set(key, srcHeaders[key]);
    var out = new Response(null, {
      status: Number(resp.code) || 0,
      statusText: '',
      headers: h,
      url: S(resp.url) || url,
      redirected: !!(resp.url && S(resp.url) !== url)
    });
    out.__text = S(resp.body);
    out.__raw = resp.raw !== undefined && resp.raw !== null ? S(resp.raw) : null;
    out.ok = out.status >= 200 && out.status < 300;
    return out;
  }

  g.fetch = function (input, options) {
    try {
      var req = new Request(input, options || {});
      if (req.signal && req.signal.aborted) {
        return syncThen(makeError('AbortError', 'The operation was aborted.'), true);
      }
      var method = S(req.method || 'GET').toUpperCase();
      var headers = new Headers(req.headers);
      var body = req.body;
      var binary = false;
      var payload = '';
      if (body !== undefined && body !== null) {
        if (body instanceof FormData) {
          var enc = body.__encode();
          payload = enc.body;
          binary = true;
          if (!headers.has('content-type')) headers.set('content-type', enc.contentType);
        } else if (body instanceof URLSearchParams) {
          payload = body.toString();
          if (!headers.has('content-type')) headers.set('content-type', 'application/x-www-form-urlencoded;charset=UTF-8');
        } else if (body instanceof Blob) {
          payload = latin1FromBytes(body.__bytes());
          binary = true;
          if (!headers.has('content-type') && body.type) headers.set('content-type', body.type);
        } else if (isBinary(body)) {
          payload = latin1FromBytes(toBytes(body));
          binary = true;
        } else {
          payload = S(body);
        }
      }
      if (method !== 'GET' && method !== 'HEAD' && !headers.has('origin') && location.origin && location.origin !== 'null') {
        headers.set('origin', location.origin);
      }
      if (!headers.has('referer') && location.href && /^https?:/i.test(location.href)) headers.set('referer', location.href);
      if (!headers.has('accept')) headers.set('accept', '*/*');
      if (!headers.has('accept-language')) headers.set('accept-language', 'zh-CN,zh;q=0.9,en;q=0.8');
      var follow = req.redirect !== 'manual' && req.redirect !== 'error';
      var resp = responseFromHost(method, absoluteUrl(req.url), payload, headers.__toObject(), binary, follow);
      return syncThen(resp);
    } catch (e) {
      return syncThen(e, true);
    }
  };

  // ---------- XMLHttpRequest ----------
  function XMLHttpRequest() {
    this.readyState = 0;
    this.status = 0;
    this.statusText = '';
    this.responseText = '';
    this.response = '';
    this.responseXML = null;
    this.responseType = '';
    this.responseURL = '';
    this.timeout = 0;
    this.withCredentials = false;
    this.onreadystatechange = null;
    this.onloadstart = null;
    this.onprogress = null;
    this.onload = null;
    this.onerror = null;
    this.onloadend = null;
    this.onabort = null;
    this.ontimeout = null;
    this.__headers = {};
    this.__listeners = {};
    this.__method = 'GET';
    this.__url = '';
    this.__async = true;
    this.__respHeaders = {};
    this.__aborted = false;
    this.upload = { addEventListener: function () {}, removeEventListener: function () {} };
  }
  XMLHttpRequest.prototype.open = function (method, url, async, user, password) {
    this.__method = S(method || 'GET').toUpperCase();
    this.__url = absoluteUrl(url);
    this.__async = async === undefined ? true : !!async;
    this.__user = user;
    this.__password = password;
    this.__aborted = false;
    this.readyState = 1;
    this.__fire('readystatechange');
  };
  XMLHttpRequest.prototype.setRequestHeader = function (key, value) {
    this.__headers[S(key)] = S(value);
  };
  XMLHttpRequest.prototype.overrideMimeType = function () {};
  XMLHttpRequest.prototype.getResponseHeader = function (key) {
    var lower = S(key).toLowerCase();
    for (var k in this.__respHeaders) {
      if (hasOwn(this.__respHeaders, k) && S(k).toLowerCase() === lower) return S(this.__respHeaders[k]);
    }
    return null;
  };
  XMLHttpRequest.prototype.getAllResponseHeaders = function () {
    var lines = [];
    for (var key in this.__respHeaders) {
      if (hasOwn(this.__respHeaders, key)) lines.push(S(key).toLowerCase() + ': ' + S(this.__respHeaders[key]));
    }
    return lines.join('\r\n');
  };
  XMLHttpRequest.prototype.addEventListener = function (type, listener) {
    if (typeof listener !== 'function') return;
    var key = S(type);
    (this.__listeners[key] = this.__listeners[key] || []).push(listener);
  };
  XMLHttpRequest.prototype.removeEventListener = function (type, listener) {
    var list = this.__listeners[S(type)];
    if (!list) return;
    for (var i = list.length - 1; i >= 0; i--) if (list[i] === listener) list.splice(i, 1);
  };
  XMLHttpRequest.prototype.dispatchEvent = function (event) {
    if (!event || !event.type) return true;
    this.__fire(S(event.type));
    return true;
  };
  XMLHttpRequest.prototype.abort = function () {
    this.__aborted = true;
    this.readyState = 0;
    this.status = 0;
    this.statusText = '';
    this.responseText = '';
    this.response = '';
    this.__fire('abort');
    this.__fire('loadend');
  };
  XMLHttpRequest.prototype.__fire = function (type) {
    var event = { type: type, target: this, currentTarget: this, srcElement: this, loaded: 0, total: 0, lengthComputable: false };
    var own = this['on' + type];
    if (typeof own === 'function') {
      try { own.call(this, event); } catch (e) { try { console.error(e); } catch (_e) {} }
    }
    var listeners = this.__listeners[type];
    if (listeners && listeners.length) {
      var copy = listeners.slice();
      for (var i = 0; i < copy.length; i++) {
        try { copy[i].call(this, event); } catch (e2) { try { console.error(e2); } catch (_e2) {} }
      }
    }
  };
  XMLHttpRequest.prototype.send = function (body) {
    if (this.__aborted) return;
    if (this.readyState !== 1) this.open(this.__method, this.__url);
    var headers = new Headers();
    for (var key in this.__headers) if (hasOwn(this.__headers, key)) headers.set(key, this.__headers[key]);
    var payload = '';
    var binary = false;
    if (body !== undefined && body !== null) {
      if (body instanceof FormData) {
        var enc = body.__encode();
        payload = enc.body;
        binary = true;
        if (!headers.has('content-type')) headers.set('content-type', enc.contentType);
      } else if (body instanceof URLSearchParams) {
        payload = body.toString();
        if (!headers.has('content-type')) headers.set('content-type', 'application/x-www-form-urlencoded;charset=UTF-8');
      } else if (body instanceof Blob) {
        payload = latin1FromBytes(body.__bytes());
        binary = true;
        if (!headers.has('content-type') && body.type) headers.set('content-type', body.type);
      } else if (isBinary(body)) {
        payload = latin1FromBytes(toBytes(body));
        binary = true;
      } else {
        payload = S(body);
      }
    }
    if (this.__method !== 'GET' && this.__method !== 'HEAD' && !headers.has('origin') && location.origin && location.origin !== 'null') {
      headers.set('origin', location.origin);
    }
    if (!headers.has('referer') && location.href && /^https?:/i.test(location.href)) headers.set('referer', location.href);
    if (!headers.has('accept')) headers.set('accept', '*/*');
    if (!headers.has('accept-language')) headers.set('accept-language', 'zh-CN,zh;q=0.9,en;q=0.8');
    if (this.__user && !headers.has('authorization')) {
      try { headers.set('authorization', 'Basic ' + btoaImpl(S(this.__user) + ':' + S(this.__password))); } catch (e) {}
    }
    this.__fire('loadstart');
    var resp = responseFromHost(this.__method, this.__url, payload, headers.__toObject(), binary, true);
    if (this.__aborted) return;
    this.status = resp.status;
    this.statusText = resp.statusText;
    this.responseURL = resp.url || this.__url;
    this.__respHeaders = {};
    resp.headers.forEach(function (value, name) { this.__respHeaders[name] = value; }, this);
    var text = S(resp.__text);
    this.responseText = text;
    this.readyState = 2;
    this.__fire('readystatechange');
    this.readyState = 3;
    this.__fire('readystatechange');
    this.__fire('progress');
    var rt = S(this.responseType).toLowerCase();
    if (rt === 'json') {
      try { this.response = JSON.parse(text); } catch (e3) { this.response = null; }
    } else if (rt === 'arraybuffer') {
      var bytes = resp.__bytes();
      var buf = new ArrayBuffer(bytes.length);
      new Uint8Array(buf).set(bytes);
      this.response = buf;
      this.responseText = '';
    } else if (rt === 'blob') {
      this.response = new Blob([resp.__bytes()], { type: resp.headers.get('content-type') || '' });
      this.responseText = '';
    } else {
      this.response = text;
    }
    this.readyState = 4;
    this.__fire('readystatechange');
    if (this.status >= 200 && this.status < 400) this.__fire('load');
    else this.__fire('error');
    this.__fire('loadend');
  };
  g.XMLHttpRequest = XMLHttpRequest;

  // ---------- timers ----------
  var timers = [];
  var timerSeq = 1;
  function addTimer(fn, delay, repeat, args) {
    var id = timerSeq++;
    var d = Number(delay);
    if (!isFinite(d) || d < 0) d = 0;
    timers.push({ id: id, fn: fn, args: args || [], due: Date.now() + d, delay: d, repeat: !!repeat });
    return id;
  }
  g.setTimeout = function (fn, delay) { return addTimer(fn, delay, false, Array.prototype.slice.call(arguments, 2)); };
  g.setInterval = function (fn, delay) { return addTimer(fn, delay, true, Array.prototype.slice.call(arguments, 2)); };
  function removeTimer(id) {
    id = Number(id);
    for (var i = timers.length - 1; i >= 0; i--) if (timers[i].id === id) timers.splice(i, 1);
  }
  g.clearTimeout = removeTimer;
  g.clearInterval = removeTimer;
  g.requestAnimationFrame = function (fn) { return addTimer(fn, 16, false, [Date.now()]); };
  g.cancelAnimationFrame = removeTimer;
  g.queueMicrotask = function (fn) {
    if (typeof fn !== 'function') return;
    try { Promise.resolve().then(fn); } catch (e) { addTimer(fn, 0, false, []); }
  };
  g.__flushTimers = function () {
    var ran = 0;
    var fired = {};
    var guard = 0;
    while (timers.length && guard++ < 500) {
      var idx = -1;
      for (var i = 0; i < timers.length; i++) {
        if (timers[i].repeat && fired[timers[i].id]) continue;
        if (idx < 0 || timers[i].due < timers[idx].due) idx = i;
      }
      if (idx < 0) break;
      var t = timers.splice(idx, 1)[0];
      if (t.repeat) {
        fired[t.id] = true;
        t.due = Date.now() + Math.max(1, t.delay || 1);
        timers.push(t);
      }
      try {
        if (typeof t.fn === 'function') t.fn.apply(g, t.args);
        else if (typeof t.fn === 'string') (0, eval)(t.fn);
      } catch (e) {
        try { console.error(e); } catch (_e) {}
      }
      ran++;
    }
    return ran;
  };
  g.__clearTimers = function () { timers = []; };

  // ---------- storage / performance / navigator ----------
  function makeStorage() {
    var data = {};
    var api = {
      getItem: function (k) { k = S(k); return hasOwn(data, k) ? data[k] : null; },
      setItem: function (k, v) { data[S(k)] = S(v); },
      removeItem: function (k) { delete data[S(k)]; },
      clear: function () { data = {}; },
      key: function (i) {
        var keys = Object.keys(data);
        var idx = Number(i);
        return idx >= 0 && idx < keys.length ? keys[idx] : null;
      }
    };
    Object.defineProperty(api, 'length', { get: function () { return Object.keys(data).length; } });
    if (typeof Proxy === 'function') {
      try {
        return new Proxy(api, {
          get: function (target, prop) {
            if (typeof prop === 'string' && !(prop in target)) {
              return hasOwn(data, prop) ? data[prop] : undefined;
            }
            return target[prop];
          },
          set: function (target, prop, value) {
            if (typeof prop === 'string' && !(prop in target)) {
              api.setItem(prop, value);
              return true;
            }
            target[prop] = value;
            return true;
          },
          deleteProperty: function (target, prop) {
            if (typeof prop === 'string' && hasOwn(data, prop)) {
              delete data[prop];
              return true;
            }
            return true;
          }
        });
      } catch (e) {}
    }
    return api;
  }
  if (!g.localStorage) g.localStorage = makeStorage();
  if (!g.sessionStorage) g.sessionStorage = makeStorage();

  if (!g.performance) {
    var perfStart = Date.now();
    g.performance = {
      now: function () { return Date.now() - perfStart; },
      timeOrigin: perfStart,
      timing: { navigationStart: perfStart, loadEventEnd: perfStart },
      mark: function () {},
      measure: function () {},
      clearMarks: function () {},
      clearMeasures: function () {}
    };
  }
  if (!g.screen) g.screen = { width: 1280, height: 800, availWidth: 1280, availHeight: 800, colorDepth: 24, pixelDepth: 24 };

  try {
    g.window = g;
    g.self = g;
    g.top = g;
    g.parent = g;
    g.frames = g;
  } catch (e) {}
  try {
    if (!g.navigator) g.navigator = {};
    var nav = g.navigator;
    if (!nav.userAgent) nav.userAgent = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36';
    if (!nav.appVersion) nav.appVersion = nav.userAgent.replace(/^Mozilla\//, '');
    if (!nav.platform) nav.platform = 'Win32';
    if (!nav.language) nav.language = 'zh-CN';
    if (!nav.languages) nav.languages = ['zh-CN', 'zh', 'en'];
    if (!nav.vendor) nav.vendor = 'Google Inc.';
    if (nav.cookieEnabled === undefined) nav.cookieEnabled = true;
    if (nav.onLine === undefined) nav.onLine = true;
    if (!nav.hardwareConcurrency) nav.hardwareConcurrency = 4;
  } catch (e) {}
  try {
    g.console = g.console || {
      log: function () { try { java.log(Array.prototype.join.call(arguments, ' ')); } catch (e) {} },
      info: function () { try { java.log(Array.prototype.join.call(arguments, ' ')); } catch (e) {} },
      warn: function () { try { java.log(Array.prototype.join.call(arguments, ' ')); } catch (e) {} },
      error: function () { try { java.log(Array.prototype.join.call(arguments, ' ')); } catch (e) {} },
      debug: function () {}
    };
  } catch (e) {}
  g.__webShimInstalled = true;
})();