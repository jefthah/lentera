// Package config reads the Lentera server settings from environment variables.
package config

import (
	"errors"
	"fmt"
	"os"
	"strconv"
)

// LocalDatabaseURL points at the PostgreSQL container from compose.dev.yml.
const LocalDatabaseURL = "postgres://lentera:lentera-dev@127.0.0.1:54330/lentera?sslmode=disable"

// minimumSecretLength keeps LOGIN_CODE_SECRET long enough to resist guessing.
const minimumSecretLength = 32

// Defaults for background storage, in GiB.
const (
	defaultBackgroundQuotaGB = 10
	defaultStorageMinFreeGB  = 20
)

// Config holds the settings the server needs at startup.
type Config struct {
	Environment     string
	HTTPAddress     string
	DatabaseURL     string
	LoginCodeSecret string
	ResendAPIKey    string
	MailFrom        string
	// StorageDir holds uploaded background pictures and videos.
	StorageDir string
	// BackgroundQuota is how many bytes of backgrounds one account may keep.
	BackgroundQuota int64
	// StorageMinFree is how much disk space must stay free; uploads that would use it are refused.
	StorageMinFree int64
}

// Load reads the configuration. Outside APP_ENV=local, DATABASE_URL and LOGIN_CODE_SECRET are
// required; production also requires RESEND_API_KEY. MAIL_FROM is required with RESEND_API_KEY.
// Background files go to STORAGE_DIR (default "data"); BACKGROUND_QUOTA_GB and
// STORAGE_MIN_FREE_GB are whole GiB.
func Load() (Config, error) {
	cfg := Config{
		Environment:     valueOrDefault("APP_ENV", "local"),
		HTTPAddress:     valueOrDefault("HTTP_ADDR", "127.0.0.1:8310"),
		DatabaseURL:     os.Getenv("DATABASE_URL"),
		LoginCodeSecret: os.Getenv("LOGIN_CODE_SECRET"),
		ResendAPIKey:    os.Getenv("RESEND_API_KEY"),
		MailFrom:        os.Getenv("MAIL_FROM"),
		StorageDir:      valueOrDefault("STORAGE_DIR", "data"),
	}
	var err error
	if cfg.BackgroundQuota, err = gibibytes("BACKGROUND_QUOTA_GB", defaultBackgroundQuotaGB, 1); err != nil {
		return Config{}, err
	}
	if cfg.StorageMinFree, err = gibibytes("STORAGE_MIN_FREE_GB", defaultStorageMinFreeGB, 0); err != nil {
		return Config{}, err
	}

	switch cfg.Environment {
	case "local", "staging", "production":
	default:
		return Config{}, fmt.Errorf("APP_ENV %q tidak dikenal; pakai local, staging, atau production", cfg.Environment)
	}
	local := cfg.Environment == "local"

	if cfg.DatabaseURL == "" {
		if !local {
			return Config{}, errors.New("DATABASE_URL wajib diisi jika APP_ENV bukan local")
		}
		cfg.DatabaseURL = LocalDatabaseURL
	}

	if cfg.LoginCodeSecret == "" && !local {
		return Config{}, errors.New("LOGIN_CODE_SECRET wajib diisi jika APP_ENV bukan local")
	}
	if cfg.LoginCodeSecret != "" && len(cfg.LoginCodeSecret) < minimumSecretLength {
		return Config{}, fmt.Errorf("LOGIN_CODE_SECRET minimal %d karakter", minimumSecretLength)
	}

	if cfg.ResendAPIKey == "" && cfg.Environment == "production" {
		return Config{}, errors.New("RESEND_API_KEY wajib diisi di production agar kode masuk benar-benar terkirim")
	}
	if cfg.ResendAPIKey != "" && cfg.MailFrom == "" {
		return Config{}, errors.New("MAIL_FROM wajib diisi jika RESEND_API_KEY diisi, misalnya: Lentera <masuk@domain-anda>")
	}

	return cfg, nil
}

// gibibytes reads a whole number of GiB from the environment and returns bytes.
func gibibytes(name string, fallback, least int64) (int64, error) {
	raw := os.Getenv(name)
	if raw == "" {
		return fallback << 30, nil
	}
	value, err := strconv.ParseInt(raw, 10, 64)
	if err != nil || value < least || value > 1<<20 {
		return 0, fmt.Errorf("%s harus bilangan bulat GB dari %d sampai %d", name, least, 1<<20)
	}

	return value << 30, nil
}

func valueOrDefault(name, fallback string) string {
	if value := os.Getenv(name); value != "" {
		return value
	}

	return fallback
}
