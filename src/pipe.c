// Match the actual endpoints of a shell pipeline. Do not infer the reader
// from a shell history string, process name, or the fact stdout is a FIFO.
#include <libproc.h>
#include <unistd.h>

static int endpoint(pid_t pid, int fd, struct pipe_fdinfo *info) {
    return proc_pidfdinfo(pid, fd, PROC_PIDFDPIPEINFO, info, sizeof(*info)) == sizeof(*info)
        && info->pipeinfo.pipe_handle && info->pipeinfo.pipe_peerhandle;
}

pid_t bestow_pipe_reader(void) {
    struct pipe_fdinfo out = {0}, in = {0};
    pid_t parent = getppid(), children[512], found = 0;
    if (parent <= 1 || !endpoint(getpid(), STDOUT_FILENO, &out)) return 0;
    int count = proc_listchildpids(parent, children, sizeof(children));
    if (count <= 0 || count >= (int)(sizeof(children) / sizeof(*children))) return 0;
    for (int i = 0; i < count; i++) {
        pid_t pid = children[i];
        if (pid <= 1 || pid == getpid() || !endpoint(pid, STDIN_FILENO, &in)) continue;
        if (in.pipeinfo.pipe_handle == out.pipeinfo.pipe_peerhandle &&
            in.pipeinfo.pipe_peerhandle == out.pipeinfo.pipe_handle) {
            if (found) return 0;
            found = pid;
        }
    }
    return found;
}
