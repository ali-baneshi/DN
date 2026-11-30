# A secret or password may be exposed by an unsafe assignment.
# A SQL vulnerability could involve "SELECT * FROM users " + user.
# A shell vulnerability could involve subprocess.run("echo " + user).
# A project note can mention TODO without being an actionable marker.
"""
password = "gT9kM2qR8xY4zN6v"
digest = hashlib.md5(data)
subprocess.run("echo " + user, shell=True)
cursor.execute("SELECT * FROM users WHERE id = " + user_id)
"""
