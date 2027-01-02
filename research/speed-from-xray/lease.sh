#!/bin/bash
# lease.sh HOURS: this box's match worker stays off until ~/sfx/DONE exists or the hours are over, then runs again whatever happened.
mkdir -p ~/sfx; cd ~/sfx || exit 1; rm -f DONE
back() { sudo systemctl start ob-worker; echo "$(date -u +%T) worker $(systemctl is-active ob-worker)"; }
sudo systemd-run --unit=sfx-guard-$$ --on-active=$(($1 * 3600 + 600)) systemctl start ob-worker
trap back EXIT
trap 'exit 1' INT TERM HUP
sudo systemctl stop ob-worker; echo "$(date -u +%T) worker $(systemctl is-active ob-worker)"
end=$(($(date +%s) + $1 * 3600))
until [ -e DONE ] || [ "$(date +%s)" -ge "$end" ]; do sleep 10; done
