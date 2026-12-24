package main

import (
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/hex"
	"fmt"
	"net/http"
	"strings"
)

const sessionCookie = "sid"

func hashPassword(pw string) string {
	salt := make([]byte, 16)
	rand.Read(salt)
	h := sha256.Sum256(append(salt, []byte(pw)...))
	for i := 0; i < 40000; i++ {
		h = sha256.Sum256(h[:])
	}
	return hex.EncodeToString(salt) + "$" + hex.EncodeToString(h[:])
}

func verifyPassword(pw, stored string) bool {
	parts := strings.SplitN(stored, "$", 2)
	if len(parts) != 2 {
		return false
	}
	salt, err := hex.DecodeString(parts[0])
	if err != nil {
		return false
	}
	h := sha256.Sum256(append(salt, []byte(pw)...))
	for i := 0; i < 40000; i++ {
		h = sha256.Sum256(h[:])
	}
	want, _ := hex.DecodeString(parts[1])
	return subtle.ConstantTimeCompare(h[:], want) == 1
}

func currentUser(r *http.Request) *User {
	c, err := r.Cookie(sessionCookie)
	if err != nil {
		return nil
	}
	return sessionUser(c.Value)
}

func setSessionCookie(w http.ResponseWriter, token string) {
	http.SetCookie(w, &http.Cookie{Name: sessionCookie, Value: token, Path: "/", HttpOnly: true, SameSite: http.SameSiteLaxMode, MaxAge: 30 * 24 * 3600})
}

func clearSessionCookie(w http.ResponseWriter) {
	http.SetCookie(w, &http.Cookie{Name: sessionCookie, Value: "", Path: "/", HttpOnly: true, SameSite: http.SameSiteLaxMode, MaxAge: -1})
}

func validUsername(u string) bool {
	u = strings.TrimSpace(u)
	if len([]rune(u)) < 2 || len([]rune(u)) > 24 {
		return false
	}
	for _, c := range u {
		if c < 33 || c == '<' || c == '>' || c == '"' || c == '\'' || c == '/' || c == '\\' {
			return false
		}
	}
	return true
}

func _unusedAuth() { _ = fmt.Sprintf }
