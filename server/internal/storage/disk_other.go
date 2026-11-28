//go:build !linux

package storage

// freeSpace is unknown outside Linux, where the server does not run in production.
func freeSpace(string) (int64, error) { return -1, nil }
