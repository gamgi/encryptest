# Design

`README.md` gives an overview of the tool and how to use it.

## Limitations

The tool does not have all the functions in this file yet.
At this time, these limitations apply:

- Only the commands `encr init`, `encr encrypt`, `encr decrypt`, `encr status`, `encr run`, `encr ci`, `encr keygen`, `encr maintainer`, `encr keys sync`, `encr keys rotate` and `encr textconv` are available.
- The sandbox shows `~/.ssh`, `~/.config/encryptest` and the personal key file.
- `encr run` and `encr ci` do not have an option for the sandbox backend.
  The only sandbox is bubblewrap.
  `encr ci` stops with an error if you do not give `--hardened` or `--trusted`.
- `encr ci` finds the result only in the output of `cargo test` and `pytest`.
- Encryptest operates only on Unix, for example Linux and macOS.
- Encryptest finds the files in `test-files.include` and `test-files.extend-include`.
  Each of these files must be a Rust file (`*.rs`) or a Python file (`*.py`, `*.pyw` or `*.pyi`).
  The default Python files are `test_*.py` and `*_test.py`, the files that pytest collects by default.
  If you give the path of a file, encryptest uses the file also if `[test-files]` excludes it.
- Encryptest reads only the `.gitignore` files in the project directory and its subdirectories.
  It does not read `.git/info/exclude` and the global gitignore file.
- To find the git directory, encryptest reads only the `.git` directory or the `.git` file.
  It does not read the environment variables `GIT_DIR`, `GIT_WORK_TREE` and `GIT_CEILING_DIRECTORIES`.
- In Rust files, encryptest finds only the functions with one of these attributes: `#[test]`, `#[tokio::test]`, `#[rstest]`, `#[test_case]` and `#[async_std::test]`.
  Encryptest does not find the tests that macros make, for example `proptest!`.
- A Rust test can return only `()` or a `Result`.
  If a test returns a different type, `encr encrypt` stops with an error.
- In Python files, encryptest finds only the test functions that pytest finds by default.
  These are the functions with a name that starts with `test`, at the module level or in a class with a name that starts with `Test`.
- From `encryptest.toml`, encryptest uses only `project.epoch`, `[test-files]`, `[data-files]`, `encrypt.note` and `[maintainers]`.
  It accepts `encrypt.parts`, `encrypt.style` and `encrypt.license`, but it ignores them.
  If `encryptest.toml` contains a key that is not in "Configuration", each command that reads `encryptest.toml` stops with an error.

## Configuration

The configuration file is `encryptest.toml`.

```toml
[project]
epoch = 3                      # The epoch of the project key. The default is 1.

[test-files]                   # Optional. The keys are the same as in ruff.
include = ["*.rs", "test_*.py", "*_test.py"]  # The default is ["*.rs", "test_*.py", "*_test.py"].
extend-include = ["*.pyw"]
exclude = [".*/", "target/"]   # The default is [".*/", "target/"]: the hidden directories and the target directories.
extend-exclude = ["third_party", "examples/**/test_*.py"]
respect-gitignore = true

[data-files]                   # Optional. See "Data files". The keys are the same as in [test-files], and also parts.
include = ["**/snapshots/*.snap", "tests/golden/**"]  # The default is [].
exclude = [".*/", "target/"]   # The default is [".*/", "target/"].
respect-gitignore = true
parts = ["content"]            # The parts of each data file to encrypt. The default and the only value is ["content"].

[encrypt]                      # Optional. See "Encryption".
parts = ["body"]               # The parts of each test to encrypt: "body" and "name". The default is ["body"].
style = "block"                # The comment style of the encrypted block. The default is "block".
note = "see README.md"         # Text to add after the marker. The default is "encrypted test".
license = "LicenseRef-Tests"   # The SPDX license expression of the encrypted tests.

# To add maintainers, run `encr maintainer add`.
[maintainers]                  # name = [personal public keys]
alice = ["ssh-ed25519 AAAA... alice@laptop"]
ci    = ["age1..."]
```

## Encryption

`encr encrypt [<path>...]` replaces the body of each test with an encrypted block.
If you do not give a path, `encr encrypt` and `encr decrypt` use all the files of the project.
The encrypted block is the envelope: the marker line and the payload.
To also encrypt the test names, add `"name"` to `encrypt.parts`.

To keep a test in plain text, put the comment `encr-exclude` on the line before the test and its attributes or decorators.
In Rust, the line is `// encr-exclude`.
In Python, the line is `# encr-exclude`.
The line can have indentation, but no other text.
`encr status --check` does not report this test.
`encr decrypt`, `encr run` and `encr ci` decrypt this test if it is encrypted.
To keep all the tests of a file in plain text, use `test-files.extend-exclude`.

If you give the path of a file, encryptest uses the file also if the configuration excludes it.
If the file is in `data-files.include`, encryptest encrypts the whole file (see "Data files").
Other files are test files.
If a test file contains no tests, plain or encrypted, `encr encrypt` stops with an error.
If the file is already an encrypted data file, `encr encrypt` does not change it.

The marker has the form `encryptest <format version>e<epoch>`, for example `encryptest 1e3`.
The format version is 1.
If encryptest does not know the format version of an envelope, it does not decrypt the envelope.
The epoch tells encryptest which project key to use for decryption.

If you set `encrypt.license`, encryptest adds SPDX snippet tags around the encrypted block.
Thus, the license applies only to the encrypted block.
The other lines in the file keep the license of the file.

### Styles

`encrypt.style = "block"` puts the encrypted block in a block comment.
In Python, the block comment is a string.
This example uses `encrypt.license = "LicenseRef-Tests"`:

```python
def test_example_encrypted():
    # SPDX-SnippetBegin
    # SPDX-License-Identifier: LicenseRef-Tests
    """encryptest 1e3 - see README.md
    YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBq
    """
    # SPDX-SnippetEnd
```

The body of an encrypted test is valid code that does nothing.
Thus, if you run an encrypted test without decryption, the test passes.

In Python, the string of the encrypted block is a valid body.
Thus, `encr encrypt` does not add `pass`.
Version 0.3.0 and earlier versions added `pass` after the encrypted block, and the commands also read these tests.
If you decrypt such a test and encrypt it again, `encr encrypt` does not write the `pass` line.
If the test did not change, its ciphertext stays the same (see "Cache").

A test that must panic, for example a Rust test with `#[should_panic]`, passes only if it panics.
Thus, the body of this test ends with a panic, for example `panic!("test encrypted");`.
If the attribute has an `expected` text, the panic message contains this text:

```rust
#[test]
#[should_panic(expected = "overflow")]
fn overflows() {
    /* encryptest 1e1 - encrypted test
    YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBq
    */
    panic!("test encrypted: {}", "overflow");
}
```

A Rust test that returns a `Result` must give a value.
Thus, the body of this test ends with `Ok(())`.

### Data files

A data file is a file that a test reads, for example a snapshot, a golden file or a fixture.
`[data-files]` selects the data files.
As in gitignore, a directory pattern, for example `tests/data/`, selects all the files in the directory.
Encryptest encrypts each data file completely, in place.
The path of the file does not change.
If a file is in `[test-files]` and in `[data-files]`, it is a data file.

The encrypted data file is an envelope without a comment:

```
encryptest 1e3 - see README.md
YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBq
```

The marker line is the same as in a test.
The payload is the age ciphertext of the bytes of the file.
Thus, a data file can be a binary file, and decryption gives the same bytes.
The file ends with a newline.

A file is an encrypted data file only if these conditions are true:

- The first line is a marker with a known format version.
- The file has one or more other lines.
- Each other line contains only base64 characters, and it has 1 to 64 characters.

`encr status` gives the number of encrypted data files and the number of plain data files.
It gives the path of each plain data file, and then the line `N of M data files are not encrypted`.
`encr status --check` stops with an error if a file in `[data-files]` is not encrypted.

`data-files.parts` accepts only `"content"`.
Encryptest does not encrypt the names of the data files.
If `data-files.parts` contains a different value, each command that reads `encryptest.toml` stops with an error.

The names, the number and the sizes of the data files stay visible.
Use data files to hide the data of the tests, not to keep secrets.
All maintainers and the CI key can decrypt the data files, and a rotation does not encrypt them again.
Keep secrets in the secret store of your CI.

A person without a key can add a data file in plain text, and then run `encr encrypt`.
To change an encrypted data file, a maintainer decrypts it.
A plain test that reads an encrypted data file fails without the key.
Thus, do not put the data files of plain tests in `[data-files]`.

## Decryption

Data at rest is the ciphertext in the files and in git.
Data in use is the plaintext after decryption.
Encryptest protects data at rest.
The protection of data in use is limited (see "Restoration", "Diff driver" and "Running tests").

`encr decrypt [<path>...]` replaces each encrypted block with the plaintext test.
It also replaces each encrypted data file with its plaintext.
Then you can change the test or the data file.
Before you commit, run `encr encrypt`.

The content of a file tells encryptest how to decrypt it, not the configuration.
`encr run` and `encr ci` decrypt in the same way.

### Cache

Age uses new random data each time that it encrypts.
Thus, if `encr encrypt` encrypts an unchanged test again, the ciphertext changes, and git shows the test as changed.
To prevent this, `encr decrypt` saves data in the cache, and `encr encrypt` uses this data again.

For each test that `encr decrypt` decrypts, it adds an entry to the cache.
The entry contains the SHA-256 hash of the plaintext body, the epoch and the payload of the envelope.
The cache has one file for each source file, at the same relative path in the directory `cache/`.
The cache is next to the backup directory (see "Restoration").

`encr encrypt` uses an entry again if these conditions are true:

- The entry is in the cache file of the same source file.
- The hash in the entry is the hash of the plaintext body.
- The epoch in the entry is the current epoch.

Then `encr encrypt` writes the marker line with the current `encrypt.note`, and the saved payload.
It uses each entry only one time.
Thus, two tests with the same body do not get the same ciphertext.
A changed test, or a test of an old epoch, gets a new ciphertext.
`encr encrypt` does not read a private key, because it does not decrypt the payload.

For each data file that `encr decrypt` decrypts, it adds one entry to the cache file of that data file.
The entry contains the SHA-256 hash of the plaintext bytes, the epoch and the payload.
`encr encrypt` uses the entry again with the same conditions.
Thus, an unchanged data file keeps its ciphertext.

The cache stays small and correct:

- After `encr encrypt` encrypts the tests of a source file, it deletes the cache file of that source file.
  Thus, the entries of changed tests and removed tests do not stay.
- When `encr encrypt` without a path completes, it deletes the directory `cache/`.
  This also deletes the cache files of the source files that you deleted or moved.
- After a rotation, the epoch of the entries is old.
  Thus, `encr encrypt` does not use them, and it deletes them with the cache file.
- `encr run` and `encr ci` do not use the cache, because they write the saved files back.

The cache contains a hash of each plaintext body, but not the plaintext.
Git does not commit the cache.

### Restoration

In trusted mode, `encr run` and `encr ci` decrypt the tests on disk.
In hardened mode, they do not change the files on disk (see "Sandbox").
Before decryption, they save the exact bytes of each file:

- In a git repository, the location is a subdirectory of `encryptest/` in the git directory, for example of `.git/encryptest/`.
  Each project has its own subdirectory, which contains the backup directory and the lock file of the project.
  The name of the subdirectory comes from the path of the project directory relative to the work tree.
  Encryptest adds `/` before this path, and then it replaces each `%` with `%25` and each `/` with `%2F`.
  Thus, the name is one file name, and each project has a different name:

  ```
  .git/encryptest/
    %2F/           # The project at the root of the work tree.
      backup/
      cache/       # See "Cache".
      lock
    %2Fbackup/     # The project in the directory `backup/`.
      backup/
      cache/
      lock
    %2Fa%2Fb/      # The project in the directory `a/b/`.
      backup/
      cache/
      lock
  ```

  Encryptest finds the git directory as git does, also from a subdirectory and in a git worktree.
  Git does not commit the files in the git directory.
- Outside a git repository, the location is `.encryptest/run/backup/`.
  The directory `.encryptest/run/` contains a `.gitignore` file with `*`.
  Thus, git ignores the backup directory, the cache and the lock file.

When the command stops, it writes the saved files back.
This occurs on a normal exit, Ctrl-C, SIGTERM and SIGHUP.
Thus, the ciphertext does not change, and git shows no changes.

The test command can change a decrypted file, for example when it updates a snapshot.
Restoration removes this change.
`encr run` gives the names of the files that changed during the run.
To keep a change, run `encr decrypt`, make the change, and then run `encr encrypt`.
`encr ci` does not give the names.

Restoration does not remove the files that the test command makes, for example `*.snap.new` and `*.pending-snap` of insta.
These files can contain plaintext.
Add them to `.gitignore`.
If a new file is in `[data-files]`, `encr status --check` reports it until you run `encr encrypt`.

If encryptest stops without restoration (SIGKILL or power loss), the next `encr` command restores the files first.
It tells you the number of files that it restored.
`encr textconv` does not restore the files (see "Diff driver").

While `encr run` or `encr ci` changes the files, it locks the file `lock` next to the backup directory.
The operating system releases the lock when the process stops, also on SIGKILL.
Thus, a command does not restore the files of an `encr run` that continues to run.
Only one `encr run` or `encr ci` can run in a project at the same time.

## Diff driver

The diff driver shows the plaintext changes of encrypted tests and encrypted data files in `git diff`, `git log -p`, `git show` and `git blame`.
Git calls `encr textconv <path>` for each version of a file.
The help text does not show `encr textconv`, because only git calls it.

To use the diff driver, do these steps:

1. In `.gitattributes`, add `diff=encryptest` for the files of `[test-files]` and of `[data-files]`.
   For example:

   ```
   *.rs diff=encryptest
   test_*.py diff=encryptest
   **/snapshots/*.snap diff=encryptest
   ```

2. In each clone, run `git config diff.encryptest.textconv "encr textconv"`.

If the git configuration does not contain `diff.encryptest.textconv`, git ignores `diff=encryptest`, and `git diff` shows the ciphertext.
Encryptest does not write `.gitattributes` or the git configuration.

Git runs the driver in the top directory of the work tree.
The driver uses the keyring of the project in that directory.
It does not read `encryptest.toml`.
For a project in a subdirectory, use a different driver name and the option `-C`.
For example, use `diff=encryptest-sub` and `git config diff.encryptest-sub.textconv "encr -C sub textconv"`.

The driver writes the file to stdout.
It does not change files.
The content of a file tells the driver how to decrypt it, as in `encr decrypt`.
For a temporary file, git keeps the file name, thus the driver can find the language of a test file from the extension.
If a file contains no envelope, the driver writes the file without changes, and it does not read a key.
If the plaintext of a data file is not UTF-8 text, the driver writes only one line: `binary data, <size> bytes, sha256 <hash>`.

The driver finds the personal key in the same sequence as `encr decrypt`, and it finds the key that matches each epoch in the same way (see "Personal key").
It never asks for a passphrase, because git calls it one time for each version of each file.
Thus, a key with a passphrase cannot decrypt in the driver.
To see the plaintext in diffs, use an age identity without a passphrase:

1. Add a key to `~/.config/encryptest/identity` (see "Add a key to the identity file").
2. Add its public key to your keys with `encr maintainer add <name> --key <public key>`.
3. Run `encr keys sync`.

When `~/.config/encryptest/identity` exists, the commands do not use your SSH key (see "Personal key").

If the driver cannot decrypt an envelope of a file, it writes the file without changes, and it writes the reason on stderr.
It exits with 0, because a different exit code stops `git diff`.
For example, this occurs if you are not a maintainer, if your key has a passphrase, or if the epoch is not in the keyring of the work tree.
The keyring contains all the epochs, thus the driver can decrypt the old versions of a file in the history.

The driver does not restore files, and it does not lock the file `lock` (see "Restoration").

The diff of a maintainer shows data in use.
Do not copy it to a public place, for example an issue or a pull request.
`git format-patch` does not use the driver, thus the patch contains the ciphertext.

Do not set `diff.encryptest.cachetextconv`.
With this setting, git keeps the output of the driver in the git directory (`refs/notes/textconv`).
Then the plaintext is data at rest without encryption.
A backup, or a push of all refs (for example `git push --mirror`), can then publish the plaintext.

## Running tests

`encr run` and `encr ci` decrypt the tests and the data files, and run the test command.
The command sets the key and the output:

| Command    | Key                 | Output                |
| ---------- | ------------------- | --------------------- |
| `encr run` | Your personal key.  | All output.           |
| `encr ci`  | `ENCRYPTEST_KEY`.   | A summary (see "Output"). |

The mode flag sets the sandbox:

- `--hardened` runs the tests in a sandbox (see "Sandbox").
  Use this mode for code that you do not trust.
  The default network access is `--network none`.
  To give network access to the tests, use `--network allow` (see "Network").
  To get the dependencies of the tests, use `--setup <cmd>` (see "Setup command").
- `--trusted` runs the tests without a sandbox.
  Encryptest cannot prevent network access without a sandbox.
  Thus, `--network` and `--setup` stop with an error if you do not give `--hardened`.

The two commands accept the same mode options, and these options have the same function.
`encr run` uses `--trusted` by default.
`encr ci` has no default mode.
You must give `--hardened` or `--trusted`.

Hardened mode is available only on Linux.
If the sandbox is not available, `--hardened` stops with an error.
Encryptest does this check before it reads a key.
Encryptest does not run the tests without the sandbox.

### Sandbox

In hardened mode, encryptest runs the test command in a sandbox of bubblewrap (`bwrap`).
Bubblewrap 0.10 or later must be in the `PATH`.
The overlays of the project directory and of the home directory need the options `--overlay-src` and `--tmp-overlay`.
These options are available in bubblewrap 0.10 and later.
Ubuntu 26.04 has a package for bubblewrap 0.11.
Ubuntu 24.04 has a package only for bubblewrap 0.9.
Thus, on Ubuntu 24.04, you must build bubblewrap 0.10 or later from source.
Encryptest does not use `sudo`.

The sandbox has these properties:

- It has its own user, mount, PID, network, IPC, UTS and cgroup namespaces.
  Thus, the test command cannot see the processes outside the sandbox, for example `encr` and the shell that started it.
- With `--network none`, the sandbox has only a loopback interface.
  The network namespace also prevents a connection to an abstract Unix socket of the host.
  With `--network allow`, the sandbox does not have its own network namespace (see "Network").
- The root file system is read-only.
  Thus, the test command can use the tools and the package caches of the computer, for example `~/.cargo/registry`.
- `/tmp`, `/run` and `/var/run` are empty file systems in memory (tmpfs).
  Thus, the test command cannot connect to the Unix sockets of the host in these directories, for example the socket of docker.
- The project directory and the home directory have an overlay in memory.
  The test command can write files there, but the files stay in memory.
- The test command cannot connect to a Unix socket of the host in the project directory or in the home directory.
  The overlay shows the socket file, but `connect` fails with `ECONNREFUSED`.
  The kernel finds a bound socket by its inode, and the inode in the overlay is not the inode of the host.
- A read-only mount does not prevent a connection to a Unix socket.
  Thus, the test command can possibly connect to a Unix socket of the host in a different directory.
  The tests do not examine this case.
- The sandbox has its own `/proc` and `/dev`.
- The test command has a new session.
  Thus, it cannot send input to the terminal.
- The environment of the test command does not contain the variables that start with `ENCRYPTEST_`.
- The sandbox does not show the keys of encryptest.
  `~/.ssh` and `~/.config/encryptest` are empty directories in memory, and the personal key file of `-i` or `ENCRYPTEST_IDENTITY` is empty.
  A personal key can decrypt all the tests, and the setup command has network access.
- The sandbox shows the other files of the home directory, because the tools of many languages are in the home directory, for example `~/.cargo` and `~/.rustup`.
  Encryptest does not know the languages of the project, thus it does not hide other directories.
  Thus, the setup command can read the other secrets in the home directory, for example the tokens of other tools, and send them to the internet.
  Use `--setup` and `--network allow` only on a computer that does not keep such secrets, for example a CI runner or a VM.
- When `encr` stops, also on SIGKILL, all the processes of the sandbox stop (`--die-with-parent`).

In hardened mode, encryptest does not change the files on disk.
It decrypts each test file and each data file into memory (memfd).
Bubblewrap writes the plaintext into the overlay of the project directory.
When the sandbox stops, the kernel deletes the overlay and the plaintext.
Thus, after a SIGKILL, the file system contains no plaintext, and there is nothing to restore.
Hardened mode does not use the backup directory and the lock file (see "Restoration").
The changes that the test command makes, for example to a snapshot, stay in the overlay, and they are deleted with it.
`encr run --hardened` does not give the names of the files that changed during the run.

Encryptest gives each memfd to bubblewrap with `--file <fd> <path>`.
Bubblewrap reads the memfd from its current offset.
Thus, encryptest sets the offset to 0 after it writes the plaintext.
The memfds stay open until bubblewrap starts.
On Ubuntu 24.04, the default soft limit of open files is 1024, and the hard limit is 524288.
On the GitHub runners `ubuntu-24.04` and `ubuntu-26.04`, the soft limit and the hard limit are 65536.
With the soft limit of 1024, a process can make only approximately 1020 memfds.
Thus, before encryptest makes the memfds, it sets the soft limit to the hard limit.
If it cannot make a memfd because of the limit, it stops with an error that gives the number of files and the limit.

Bubblewrap accepts a maximum of 9000 arguments, also with `--args <fd>`.
Each `--file` uses 3 arguments.
Thus, one sandbox can contain a maximum of approximately 2990 decrypted files.
If there are more arguments, encryptest stops with an error that gives the number of files and the limit.
The total length of the arguments has a limit of 2 MiB (`ARG_MAX`).
Bubblewrap accepted 2000 files with paths of 1000 bytes (2 MB of arguments).
Thus, encryptest gives the arguments on the command line, and it does not use `--args <fd>`.

The operating system can write memory to the swap space on disk, also the memory of a tmpfs.
Thus, plaintext can be in the swap space.

`--hardened` stops with an error in these conditions:

- The operating system is not Linux.
- Bubblewrap is not in the `PATH`, or its version is older than 0.10.
- Bubblewrap cannot make the namespaces.
  For example, on Ubuntu 24.04 and 26.04, AppArmor prevents unprivileged user namespaces by default (`kernel.apparmor_restrict_unprivileged_userns = 1`).
  On the GitHub runner `ubuntu-26.04`, the bubblewrap package can make the namespaces with this default.
  A bubblewrap that you build from source, for example in `/usr/local/bin` on Ubuntu 24.04, cannot make them with this default.
  In a container, bubblewrap usually cannot make the namespaces.

The error tells you what to do, for example `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`.

#### Network

With `--network allow`, the test command has network access.
Then malicious code under test can send the plaintext to the internet.
Use this option only for code that you trust.

A sandbox with network access shares the network of the host (`--share-net`).
This applies to the test command with `--network allow`, and always to the setup command.
Thus, the code in this sandbox can connect to these items:

- The services on `localhost` of the host.
- The local network of the host, and the metadata service of a cloud computer.
- The abstract Unix sockets of the host.

On many systems, `/etc/resolv.conf` is a link to a file in `/run`, and the sandbox has an empty `/run`.
Thus, in a sandbox with network access, encryptest shows this one file as read-only.

#### Setup command

Without `--setup`, the test command can use only the dependencies that are on the computer.
To get the dependencies, give a setup command, for example `--setup "cargo fetch"`.
Encryptest gives the setup command to `sh -c`.
You can give `--setup` only one time.
To run more than one command, use `&&`.

Encryptest does these steps:

1. It runs the setup command in a sandbox with network access.
   This sandbox has the same properties as the sandbox of the test command, but it contains no plaintext and no key.
   Encryptest saves the changes to the home directory and to the project directory as overlay layers in a temporary directory on disk.
2. When the setup command stops, all the processes of this sandbox stop.
3. Encryptest decrypts the files in memory, and runs the test command in a new sandbox.
   The overlays of this sandbox contain the saved layers as read-only layers.
   Thus, the test command sees the files of the setup command at the same paths, for example in `~/.cargo`, `node_modules/` and `.venv/`.
   Encryptest writes the decrypted files last, thus the setup command cannot replace them.
   The network setting applies only to the test command.
4. When the test command stops, encryptest deletes the temporary directory.
   It also deletes the directory after Ctrl-C, SIGTERM and SIGHUP.
   After a SIGKILL, the directory stays, but it contains no plaintext.

These are the options of bubblewrap for the home directory.
The options for the project directory are the same, with different directories in the temporary directory:

- The sandbox of the setup command uses `--overlay-src <home> --overlay <temp>/home <temp>/home-work <home>`.
  Bubblewrap writes the changes to `<temp>/home`.
- The sandbox of the test command uses `--overlay-src <home> --overlay-src <temp>/home --tmp-overlay <home>`.
  The lowest layer is first.

A test of these options with bubblewrap 0.13.1, Linux 7.0 and ext4 showed these results:

- The test command sees the new files, the changed files and the deleted files of the setup command.
  This is also true when the project directory is in the home directory.
- The temporary directory must not be in the home directory or in the project directory.
  If it is, bubblewrap stops with the error `Overlay directories may not overlap`.
  Thus, encryptest stops with an error before it runs the setup command, and tells you to set `TMPDIR` to a different directory.
- Overlayfs makes the directory `<temp>/home-work/work` without permissions, and the setup command can make read-only directories.
  Thus, encryptest must give itself the permissions of all the directories in the temporary directory before it deletes them.

The project directory is the directory that contains `encryptest.toml`.
The files that the setup command writes in other directories, for example in `/tmp`, are deleted when the setup command stops.
The files on disk in the home directory and in the project directory do not change.

`encr run` and `encr ci` show all the output of the setup command, because its sandbox contains no plaintext.
The code of a pull request can write incorrect lines to this output, for example `tests passed`.
Thus, use only the summary after this output and the exit code of `encr ci`.

If the setup command fails, encryptest does not decrypt the files, and it stops with an error.

The setup command can replace a directory of the project with a symbolic link.
If bubblewrap follows this link when it writes a decrypted file, the plaintext can go to the disk of the host.
Bubblewrap 0.13.1 does not follow such a link out of the sandbox, but the tests did not examine older versions.
Thus, encryptest stops with an error if the setup command made a symbolic link in the path of a decrypted file.
The setup command is PID 1 of its sandbox (`--as-pid-1`), so that no process of the setup command can make a link after this check.

### Output

`encr ci` does not show the output of the test command.
It shows only a summary on stderr.
The option `--output <mode>` or the environment variable `ENCRYPTEST_OUTPUT` sets the mode:

- `aggregated` shows the result and the test counts.
  This is the default.
- `result` shows only the result.

This is a summary in the `aggregated` mode:

```
decrypted 100 tests and 3 files
tests failed: 2 failed, 98 passed
```

The result is `tests passed`, `tests failed` or `unknown result`.
Encryptest finds the result in the output of `cargo test` and `pytest`.
The result is `unknown result` if the output does not contain exactly one summary of the test runner.
For example, this occurs if the build fails.

The test counts are the counts of the test runner.
Thus, the counts can include parametrized cases and tests that are not encrypted.

`encr ci` exits with 0 only if the result is `tests passed`.
For all other results, it exits with 1.

`encr ci` removes all the environment variables that start with `ENCRYPTEST_` from the environment of the test command.
This prevents accidental exposure of the key, for example in a snapshot file.
In trusted mode, it does not stop malicious code: on Linux, a process can read the environment of a process of the same user.
In hardened mode, the PID namespace of the sandbox gives this protection (see "Sandbox").

In hardened mode, the code under test can control the result and the test counts.
Thus, each run can send some data to the log.
`result` sends less data than `aggregated`.
The code under test can also control the duration of the run, and the log shows the time of each line.

Also, a `tests passed` result in hardened mode does not show that the tests pass.
Before you merge a pull request, run the tests on your computer.

### Security settings

The security settings are the mode, the output mode, the network access and the sandbox backend.
Encryptest reads the security settings only from options and environment variables.
Only the output mode has an environment variable (`ENCRYPTEST_OUTPUT`).
It does not read them from `encryptest.toml`, because a pull request can change that file.
In `encryptest.toml`, the keys `mode`, `output`, `network` and `sandbox` are security settings, in each table except `[maintainers]`.
If `encryptest.toml` contains a security setting, each command that reads `encryptest.toml` stops with an error.
The error gives the name of the key, and tells you to give the setting as an option or as an environment variable.

### Guards

Encryptest stops with an error in these conditions:

- `encr run` stops if the environment variable `CI` is set, and its value is not empty and not `false`.
  For example, `CI=true` and `CI=1` stop `encr run`.
  In CI, use `encr ci`.
- `encr ci --trusted` stops if the environment variable `GITHUB_EVENT_NAME` is `pull_request_target`.
  In this event, the code of the pull request can read the secrets.
  `encr ci --hardened` can run in this event.
- `encr ci --hardened --network allow` also stops in the event `pull_request_target`.
  In this event, the code of each pull request could send the plaintext to the internet.
  To get the dependencies, use `--setup`.
- `encr ci --hardened` stops if `actions/checkout` saved its credentials.
  Encryptest does this check before it runs the setup command, because the setup command has network access.
  It looks for one of these texts in the file `config` of the git directory:
  - `extraheader`: the token is in this file (for example v4 of `actions/checkout`).
  - `git-credentials-`: this file contains the path of a file with the token (for example v7).
  - `$RUNNER_TEMP`: this file contains the path of an SSH key.
- `--hardened` stops if the sandbox is not available (see "Sandbox").

Encryptest cannot find the steps that ran before it in the CI job.
Thus, the guards do not replace the rules in "CI".

### CI

The CI job that has `ENCRYPTEST_KEY` must obey these rules:

- The `encr` binary must be trusted, because it gets the key.
  Install a pinned version, for example with `cargo install encryptest --version <version> --locked`.
  Do not build `encr` from the commit that you test.
- Do not run code of the commit before `encr ci` in the same job.
  This includes a build, a setup step that reads files of the repository and an installation in the checkout directory.
  Install all tools before the checkout.
  A build script can change the environment of the next steps, for example with `$GITHUB_ENV` or `$GITHUB_PATH`.
- Pin each action to a commit SHA, and pin the version of the test runner.
- Do not use caches in this job.
  A cache can contain files from a different run.
- Use `encr ci --trusted` only for trusted commits.
  A trusted commit comes from a person with write access to the repository, or a maintainer examined it.
  For the other commits, use `encr ci --hardened`.
- For hardened mode, use the runner `ubuntu-26.04` or later.
  Before the checkout, install the bubblewrap package:

  ```yaml
  - run: |
      sudo apt-get update
      sudo apt-get install -y bubblewrap
  ```

  The runner does not need a change to `kernel.apparmor_restrict_unprivileged_userns` (see "Sandbox").
  The workflow `.github/workflows/ci.yml` of this repository shows how to do this.
  This workflow does not have `ENCRYPTEST_KEY`.
  Thus, it does not obey all the rules in this list.

- In `actions/checkout`, set `persist-credentials: false`.
  Without this setting, a token is in `.git/config` or in a file in `$RUNNER_TEMP`, and the code under test can read it.
- Do not put a secret other than `ENCRYPTEST_KEY` in this job.
  The setup command and the test command can read the other environment variables and the files of the runner, and the setup command has network access.
- To get the dependencies of the commit, use `--setup` (see "Setup command").
- Optional: put the secret in an environment that only the main branch can use.
  Then a push to a different branch cannot read the secret.
  But pull requests cannot run the encrypted tests.

With the CI key, a person can decrypt all the tests that are encrypted at this time.
A rotation protects only the tests that you encrypt after the rotation.

## Keys

There are two types of keys:

- A project key is an [age](https://age-encryption.org) X25519 key.
  Encryptest encrypts the tests to the project key.
- A personal key is the key of one maintainer.
  With a personal key, a maintainer can decrypt all tests.

`[maintainers]` gives the personal public keys of each maintainer.
A maintainer name can contain only the characters `a-z`, `0-9`, `_` and `-`.
This is necessary because the name is also a file name in the keyring.
If a name in `encryptest.toml` contains other characters, each command that reads `encryptest.toml` stops with an error.
`--github` changes the handle to lowercase letters.

`[project]` gives the epoch of the current project key.
Each epoch has one project key: e1, e2, and so on.
The public half of the project key is in plain text.
The private half is in the repository only in encrypted form.
The repository has one encrypted copy for each maintainer.

When you rotate the project key, a new epoch starts.
Encryptest does not automatically encrypt the tests again, because the old ciphertext is already public.

### Keyring

```
.encryptest/
  keys/                  # Committed. `encr init` and `encr keys` write here.
    e1/
      public_key         # The public key of e1 (age1...), in plain text.
      alice.age          # The private key of e1, encrypted to the keys of alice.
      alice.recipients   # The keys that alice.age is encrypted to (`age -R` format).
    e2/ ...
  run/                   # Only outside a git repository. See "Restoration".
    .gitignore           # Contains `*`.
    backup/
    cache/               # See "Cache".
    lock
```

Each `<name>.age` file is an armored age file.
The plaintext of this file is an age identity file that contains the project key.
Thus, this command recovers the private project key of e2:

```sh
age -d -i ~/.ssh/id_ed25519 .encryptest/keys/e2/alice.age
```

### Personal key

Only these commands read your private personal key:

- `encr decrypt`
- `encr run`
- `encr keys sync`
- `encr textconv`, only if you set up the diff driver and the file contains an envelope (see "Diff driver")

The other commands do not read your personal key file.
Thus, a contributor can use encryptest, and encryptest does not read the private keys of the contributor.

The commands find the personal key file in this sequence:

1. The option `-i <path>` or `--identity <path>`.
2. The environment variable `ENCRYPTEST_IDENTITY`, which contains a path.
3. `~/.config/encryptest/identity`, which is an age identity file.
4. `~/.ssh/id_ed25519`, and then `~/.ssh/id_rsa`.

The commands use the first file that exists, and they do not read the other files.
`~/.config/encryptest/identity` contains only age keys, not SSH keys.
Thus, if `~/.config/encryptest/identity` exists, the commands do not use `~/.ssh/id_ed25519` or `~/.ssh/id_rsa`.
To use an SSH key when this file exists, give the SSH key with `-i` or `ENCRYPTEST_IDENTITY`.

A personal key file is an age identity file or one SSH private key.
An age identity file can contain one or more age keys, one key on each line.
Thus, you can have a different key for each project in one file.
This applies to `~/.config/encryptest/identity`, and also to a file that you give with `-i` or `ENCRYPTEST_IDENTITY`.

For each epoch, the command finds the key in the file that matches a maintainer:

1. The command gets the public key of each key in the file.
   For an SSH key, the public key is in the key file without encryption.
   Thus, the command does not need the passphrase to get the public key.
2. It finds the `<name>.recipients` files of the epoch that contain one of these public keys.
   It compares only the type and the key of an SSH key, not the comment.
   If more than one name matches, it uses the first name in alphabetical order.
3. It decrypts `<name>.age` with the key that matches.

This applies to `encr decrypt`, `encr run`, `encr keys sync` and `encr textconv`, and to all the epochs.
Thus, a key can decrypt the tests of an old epoch also if a different key in the file matches the current epoch.

The commands tell you the key file and the name of the maintainer, for example `using key file /home/alice/.config/encryptest/identity (alice)`.
They tell you this when they use a key of a maintainer for the first time.
If the keys match different maintainers in different epochs, the commands give one line for each maintainer.

If no key in the file matches a maintainer of the epoch, the command stops with an error.
The error gives the public keys that the command tried.
It tells you to ask a maintainer to add one of these keys with `encr maintainer add <name> --key <public key>`, and then to run `encr keys sync` (see "Maintainers").
If a `<name>.age` file does not contain the project key of the epoch, the command also stops with an error.

If the key that matches is an SSH key with a passphrase, the command asks for the passphrase.
If the key does not match, the command does not ask for the passphrase.
It reads the passphrase from the terminal (`/dev/tty`), with echo off.
It asks only one time.
It does not read the passphrase from stdin, because in `encr run` stdin is for the test command.
If there is no terminal, the command stops with an error.
The error tells you to run the command in a terminal, or to give a key without a passphrase with `-i` or `ENCRYPTEST_IDENTITY`.

`encr textconv` does not tell you the key file, does not ask for a passphrase, and does not stop with an error (see "Diff driver").

`encr encrypt` does not use a personal key.
It encrypts to the public project key of the current epoch, in `.encryptest/keys/e<epoch>/public_key`.
If you give `-i` or `--identity` to `encr encrypt`, it stops with an error.
The error tells you this, and gives the commands that read a personal key: `encr decrypt`, `encr run`, `encr keys sync` and `encr textconv`.
`encr encrypt` ignores `ENCRYPTEST_IDENTITY`.

`encr keygen -o <path>` makes a new age identity file.
The option `-o` is necessary.
`-o -` writes the identity to stdout, for example `encr keygen -o - | gh secret set ENCRYPTEST_KEY`.
The file gets the permissions `0600`.
If the file exists, the command stops with an error.
The command writes the public key to stderr.
Keep a backup of the identity, because without it you cannot decrypt the tests.

`encr ci` does not use a personal key.
It uses only `ENCRYPTEST_KEY`, which contains one age key.

#### Add a key to the identity file

To make `~/.config/encryptest/identity` with its first key, run this command:

```sh
encr keygen -o ~/.config/encryptest/identity
```

`encr keygen -o <path>` makes the file with the permissions `0600`.
Do not use `encr keygen -o - > <path>` for a new file.
The shell makes the new file with the permissions of the umask, for example `0644`.
Then other users can read your key.

To add a key to the file, run this command:

```sh
encr keygen -o - >> ~/.config/encryptest/identity
```

The file exists, thus its permissions do not change.
Each command writes the public key of the new key to stderr.
To use the new key in a project, a maintainer adds the public key with `encr maintainer add <name> --key <public key>`, and then runs `encr keys sync` (see "Maintainers").

### Integrity

The commands `encr keys sync`, `encr keys rotate` and `encr status` check the integrity of the keys.
The keys are correct when these conditions are true:

- `.encryptest/keys/` contains the directories e1 to eN and no other directories.
- In each epoch, each maintainer has a `.age` file and a `.recipients` file.
  The epoch contains no other files than `public_key` and the files of the maintainers.
- Each `.recipients` file contains the keys of that maintainer in `[maintainers]`.
- In each epoch, each `.age` file contains the private key for the `public_key` of that epoch.

`encr status` and `encr keys rotate` check only the conditions that do not need a private key.
If a condition is false, `encr keys rotate` stops with an error, and it does not rotate the project key.
`encr keys sync` checks all the conditions.
It can check only the `.age` files that a key in your personal key file can decrypt.

### Maintainers

An existing maintainer does the steps in this section.

To add a maintainer, do these steps:

1. Add the new maintainer and their keys to `[maintainers]`.
   Use one of these commands:
   - `encr maintainer add <name> --github <handle>` adds the public SSH keys of the GitHub user.
     It adds only the `ssh-ed25519` and `ssh-rsa` keys.
   - `encr maintainer add <name> --key <public key>` adds the key that you give.
     You can use `--key` more than one time.
   - `encr maintainer add <name> --key-file <path>` adds the keys in the file.
     The file has the `age -R` format: one key on each line.
     If the path is `-`, the command reads the keys from stdin.

   The options `--key` and `--key-file` accept `age1...`, `ssh-ed25519` and `ssh-rsa` keys.

   You can also edit `[maintainers]` manually.
2. Run `encr keys sync`.
   This command encrypts the project key of each epoch to the new keys.
   Then the new maintainer can decrypt all tests.

To remove a maintainer, do these steps:

1. Remove the maintainer from `[maintainers]`.
   Use this command:
   - `encr maintainer remove <name>`

   You can also edit `[maintainers]` manually.
2. Run `encr keys sync`.
   This command deletes the files of the removed maintainer.
   Then it rotates the project key.

If you remove a key of a maintainer from `[maintainers]`, `encr keys sync` also rotates the project key.

### Rotation

A rotation creates the directory `e<epoch+1>`.
It encrypts the new project key to the current maintainers.
It also updates `project.epoch`.

A rotation does not encrypt the tests again.
Thus, a rotation protects only the tests that you encrypt after the rotation.
