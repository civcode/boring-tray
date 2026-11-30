// Temporary test copied into the pinned upstream cmd/boring package in CI.
package main

import (
    "testing"
    "github.com/alebeck/boring/internal/tunnel"
)

func TestTrayLiteralNames(t *testing.T) {
    names := []string{
        "example.local:8081", "dev/数据库", "dev\\backup", "dev\\",
        "dev&QA@v2+50%]", "dev\"quoted'!", "x=$test;|<>^~#{}", "a-äöü", "a🚀",
    }
    tunnels := make(map[string]*tunnel.Desc)
    for _, name := range names {
        tunnels[name] = &tunnel.Desc{Name: name}
        tunnels[name+"-other"] = &tunnel.Desc{Name: name+"-other"}
    }
    for _, name := range names {
        t.Run(name, func(t *testing.T) {
            keep := make(map[string]bool)
            count, err := filterGlob(tunnels, keep, name)
            if err != nil || count != 1 || !keep[name] {
                t.Fatalf("pattern %q selected %v, count %d, error %v", name, keep, count, err)
            }
        })
    }
}
