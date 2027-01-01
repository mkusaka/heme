"""Read-only Git source retrieval with explicitly pinned executable."""
import subprocess
import baseline_core as b
need=b.need
def git(a,repo,*args):
    need(b.sha_file(a.git)==a.git_sha,'exact source Git changed')
    # Trusted Git read-only blob/tree retrieval; no lazy fetch, config or hooks
    # from user's home; source repositories already pinned in the workspace.
    env={'PATH':'/usr/bin:/bin','LC_ALL':'C','HOME':str(a.git.parent),'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_NO_LAZY_FETCH':'1','GIT_NO_REPLACE_OBJECTS':'1','GIT_ALLOW_PROTOCOL':'file','GIT_TERMINAL_PROMPT':'0'}
    p=subprocess.run([str(a.git),'-C',str(repo),*args],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env,check=True)
    return p.stdout
