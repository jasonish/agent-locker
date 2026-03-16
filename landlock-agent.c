// Landlock-based agent wrapper
// Restricts write access to CWD only (or specified directories)
#define _GNU_SOURCE
#include <linux/landlock.h>
#include <sys/syscall.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <fcntl.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wordexp.h>
#include <errno.h>
#include <limits.h>

#define LL_FS_RO (LANDLOCK_ACCESS_FS_EXECUTE | LANDLOCK_ACCESS_FS_READ_FILE | LANDLOCK_ACCESS_FS_READ_DIR)
#define LL_FS_RW (LL_FS_RO | LANDLOCK_ACCESS_FS_WRITE_FILE | LANDLOCK_ACCESS_FS_REMOVE_DIR | \
                  LANDLOCK_ACCESS_FS_REMOVE_FILE | LANDLOCK_ACCESS_FS_MAKE_CHAR | \
                  LANDLOCK_ACCESS_FS_MAKE_DIR | LANDLOCK_ACCESS_FS_MAKE_REG | \
                  LANDLOCK_ACCESS_FS_MAKE_SOCK | LANDLOCK_ACCESS_FS_MAKE_FIFO | \
                  LANDLOCK_ACCESS_FS_MAKE_BLOCK | LANDLOCK_ACCESS_FS_MAKE_SYM)

static int add_path_rule(int rfd, const char *path, __u64 access) {
    int fd = open(path, O_PATH | O_CLOEXEC);
    if (fd < 0) {
        // Path might not exist yet
        return 0; // Silently skip if path doesn't exist
    }

    struct landlock_path_beneath_attr pb = {
        .parent_fd = fd,
        .allowed_access = access
    };

    int ret = syscall(__NR_landlock_add_rule, rfd, LANDLOCK_RULE_PATH_BENEATH, &pb, 0);
    close(fd);
    return ret;
}

static char* expand_path(const char *path) {
    wordexp_t exp;
    char *result = NULL;

    if (wordexp(path, &exp, WRDE_NOCMD) == 0 && exp.we_wordc > 0) {
        result = strdup(exp.we_wordv[0]);
        wordfree(&exp);
    }
    return result;
}

// Check if .git is a worktree file and return the real .git directory path
// Returns NULL if not a worktree or if .git doesn't exist
static char* get_real_git_dir(const char *dir) {
    char gitfile_path[PATH_MAX];
    snprintf(gitfile_path, sizeof(gitfile_path), "%s/.git", dir);
    
    // Check if .git exists and is a regular file (not a directory)
    struct stat st;
    if (stat(gitfile_path, &st) != 0) {
        return NULL; // .git doesn't exist
    }
    
    if (!S_ISREG(st.st_mode)) {
        return NULL; // .git is not a file (probably a directory)
    }
    
    // Read the .git file to get the real git directory
    FILE *f = fopen(gitfile_path, "r");
    if (!f) {
        return NULL;
    }
    
    char line[PATH_MAX * 2];
    char *result = NULL;
    
    if (fgets(line, sizeof(line), f)) {
        // Remove trailing newline
        line[strcspn(line, "\r\n")] = 0;
        
        // Format is: "gitdir: /path/to/repo/.git/worktrees/name"
        if (strncmp(line, "gitdir: ", 8) == 0) {
            char *worktree_path = line + 8;
            
            // Find the parent of "worktrees" directory to get the real .git directory
            // The path looks like: /repo/.git/worktrees/name
            // We want: /repo/.git
            char *worktrees = strstr(worktree_path, "/worktrees/");
            if (worktrees) {
                size_t len = worktrees - worktree_path;
                result = strndup(worktree_path, len);
                fprintf(stderr, "Detected Git worktree: adding write access to %s\n", result);
            }
        }
    }
    
    fclose(f);
    return result;
}

static void print_help(const char *progname) {
    fprintf(stderr, "Usage: %s [-C <directory>] <cmd> [args...]\n", progname);
    fprintf(stderr, "       %s [-C <directory>] opencode [args...]\n", progname);
    fprintf(stderr, "       %s [-C <directory>] claude [args...]\n", progname);
    fprintf(stderr, "       %s [-C <directory>] codex [args...]\n", progname);
    fprintf(stderr, "Runs command with write access restricted to current directory\n");
    fprintf(stderr, "\nOptions:\n");
    fprintf(stderr, "  -C <directory>  Use <directory> as context directory with write access\n");
    fprintf(stderr, "                  (instead of current directory)\n");
    fprintf(stderr, "  -h, --help      Show this help message\n");
    fprintf(stderr, "\nSpecial modes:\n");
    fprintf(stderr, "  opencode - Runs 'opencode' with optional args\n");
    fprintf(stderr, "             Also allow writes to ~/.opencode, ~/.local/share/opencode,\n");
    fprintf(stderr, "             and ~/.cache/opencode\n");
    fprintf(stderr, "  claude   - Runs 'claude --dangerously-skip-permissions' with remaining args\n");
    fprintf(stderr, "             Also allows writes to home directory (~)\n");
    fprintf(stderr, "  codex    - Runs 'codex --dangerously-bypass-approvals-and-sandbox'\n");
    fprintf(stderr, "             with remaining args\n");
    fprintf(stderr, "             Also allows writes to ~/.codex\n");
}

int main(int argc, char **argv) {
    if (argc < 2) {
        print_help(argv[0]);
        return 1;
    }

    // Check for help flag
    if (strcmp(argv[1], "-h") == 0 || strcmp(argv[1], "--help") == 0) {
        print_help(argv[0]);
        return 0;
    }

    int arg_idx = 1;
    char *context_dir = NULL;
    
    // Check for -C option
    if (strcmp(argv[arg_idx], "-C") == 0) {
        if (argc < arg_idx + 3) {
            fprintf(stderr, "Error: -C requires a directory argument and a command\n");
            return 1;
        }
        context_dir = argv[arg_idx + 1];
        arg_idx += 2;
    }

    // Get current working directory (for executing the command)
    char cwd[PATH_MAX];
    if (!getcwd(cwd, sizeof(cwd))) return perror("getcwd"), 1;

    // Determine the directory that gets write access
    char write_dir[PATH_MAX];
    if (context_dir) {
        // Resolve the context directory to absolute path
        if (realpath(context_dir, write_dir) == NULL) {
            perror("realpath");
            return 1;
        }
    } else {
        // Use current directory
        strcpy(write_dir, cwd);
    }

    // Check if this is a Git worktree and get the real .git directory
    char *real_git_dir = get_real_git_dir(write_dir);

    // Check for special mode
    int is_opencode = 0;
    int is_claude = 0;
    int is_codex = 0;
    char *opencode_cmd[] = {"opencode", NULL};
    char **exec_argv = &argv[arg_idx];

    if (strcmp(argv[arg_idx], "opencode") == 0) {
        is_opencode = 1;
        if (argc == arg_idx + 1) {
            // Just "landlock-agent opencode" - run opencode with no args
            exec_argv = opencode_cmd;
        } else {
            // "landlock-agent opencode [args...]" - pass args to opencode
            char **new_argv = malloc((argc - arg_idx + 1) * sizeof(char*));
            if (!new_argv) {
                perror("malloc");
                return 1;
            }
            
            new_argv[0] = "opencode";
            // Copy remaining arguments
            for (int i = arg_idx + 1; i < argc; i++) {
                new_argv[i - arg_idx] = argv[i];
            }
            new_argv[argc - arg_idx] = NULL;
            
            exec_argv = new_argv;
        }
    } else if (strcmp(argv[arg_idx], "claude") == 0) {
        is_claude = 1;
        // Build new argv: ["claude", "--dangerously-skip-permissions", ...remaining args]
        char **new_argv = malloc((argc - arg_idx + 2) * sizeof(char*));
        if (!new_argv) {
            perror("malloc");
            return 1;
        }
        
        new_argv[0] = "claude";
        new_argv[1] = "--dangerously-skip-permissions";
        
        // Copy remaining arguments (if any)
        for (int i = arg_idx + 1; i < argc; i++) {
            new_argv[i - arg_idx + 1] = argv[i];
        }
        new_argv[argc - arg_idx + 1] = NULL;
        
        exec_argv = new_argv;
    } else if (strcmp(argv[arg_idx], "codex") == 0) {
        is_codex = 1;
        // Build new argv: ["codex", "--dangerously-bypass-approvals-and-sandbox", ...remaining args]
        char **new_argv = malloc((argc - arg_idx + 2) * sizeof(char*));
        if (!new_argv) {
            perror("malloc");
            return 1;
        }

        new_argv[0] = "codex";
        new_argv[1] = "--dangerously-bypass-approvals-and-sandbox";

        // Copy remaining arguments (if any)
        for (int i = arg_idx + 1; i < argc; i++) {
            new_argv[i - arg_idx + 1] = argv[i];
        }
        new_argv[argc - arg_idx + 1] = NULL;

        exec_argv = new_argv;
    }

    if (is_codex) {
        char *codex_dir = expand_path("~/.codex");
        if (codex_dir) {
            if (mkdir(codex_dir, 0700) < 0 && errno != EEXIST) {
                perror("mkdir ~/.codex");
                free(codex_dir);
                return 1;
            }
            free(codex_dir);
        }
    }

    struct landlock_ruleset_attr attr = {.handled_access_fs = LL_FS_RW};
    int rfd = syscall(__NR_landlock_create_ruleset, &attr, sizeof(attr), 0);
    if (rfd < 0) {
        perror("landlock_create_ruleset");
        fprintf(stderr, "Your kernel may not support Landlock (requires Linux 5.13+)\n");
        return 1;
    }

    // Rule 1: Root filesystem - read and execute only
    if (add_path_rule(rfd, "/", LL_FS_RO) < 0) {
        perror("Failed to add root read/execute rule");
        close(rfd);
        return 1;
    }

    // Rule 2: Context directory - full access
    if (add_path_rule(rfd, write_dir, LL_FS_RW) < 0) {
        perror("Failed to add context directory write rule");
        close(rfd);
        return 1;
    }

    // Rule 2.5: Real .git directory (if this is a worktree) - full access
    if (real_git_dir) {
        if (add_path_rule(rfd, real_git_dir, LL_FS_RW) < 0) {
            fprintf(stderr, "Warning: Failed to add real git directory write rule\n");
        }
        free(real_git_dir);
    }

    // Rule 3: /tmp - full access (always)
    add_path_rule(rfd, "/tmp", LL_FS_RW);

    // Rule 4: /dev - full access (needed for /dev/null, /dev/tty, /dev/pts/*, etc.)
    add_path_rule(rfd, "/dev", LL_FS_RW);

    // Rule 5: /run/user/$UID - full access (needed for runtime directory)
    char runtime_dir[PATH_MAX];
    snprintf(runtime_dir, sizeof(runtime_dir), "/run/user/%d", getuid());
    add_path_rule(rfd, runtime_dir, LL_FS_RW);

    // Rule 6 & 7 & 8: If opencode mode, add additional paths
    if (is_opencode) {
        char *opencode_share = expand_path("~/.local/share/opencode");
        char *opencode_cache = expand_path("~/.cache/opencode");
        char *opencode_dir = expand_path("~/.opencode");

        if (opencode_share) {
            add_path_rule(rfd, opencode_share, LL_FS_RW);
            free(opencode_share);
        }

        if (opencode_cache) {
            add_path_rule(rfd, opencode_cache, LL_FS_RW);
            free(opencode_cache);
        }

        if (opencode_dir) {
            add_path_rule(rfd, opencode_dir, LL_FS_RW);
            free(opencode_dir);
        }
    }

    // Rule 9: If claude mode, add home directory with write access
    // Note: Landlock doesn't support per-file rules, only per-directory.
    // Since claude needs to write to ~/.claude.json (in home, not in ~/.claude/),
    // we grant write access to the entire home directory.
    if (is_claude) {
        char *home_dir = expand_path("~");
        if (home_dir) {
            add_path_rule(rfd, home_dir, LL_FS_RW);
            free(home_dir);
        }
    }

    // Rule 10: If codex mode, add ~/.codex with write access
    if (is_codex) {
        char *codex_dir = expand_path("~/.codex");
        if (codex_dir) {
            add_path_rule(rfd, codex_dir, LL_FS_RW);
            free(codex_dir);
        }
    }

    // Enforce restrictions
    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0)) {
        perror("Failed to set no_new_privs");
        close(rfd);
        return 1;
    }

    if (syscall(__NR_landlock_restrict_self, rfd, 0) < 0) {
        perror("Failed to enforce Landlock ruleset");
        close(rfd);
        return 1;
    }

    close(rfd);

    // Execute the target command
    execvp(exec_argv[0], exec_argv);
    perror("Failed to execute command");
    return 1;
}
