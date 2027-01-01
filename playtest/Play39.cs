// PR #39 R3 test launcher, outside the upstream source tree. .NET Framework on Windows x64.
// The game exe is only a path selector. The observer samples our own UI process's window geometry.
using System;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Diagnostics;
using System.Globalization;
using System.Windows.Forms;
using System.Runtime.InteropServices;

internal static class Play39 {
    static readonly string RunDir=AppDomain.CurrentDomain.BaseDirectory;
    static readonly string Ui=Path.Combine(RunDir,"RadarUI-only.exe");
    static readonly string Data=Path.Combine(RunDir,"data");
    static readonly string Reports=Path.GetFullPath(Path.Combine(RunDir,"..","reports"));
    static readonly CultureInfo Inv=CultureInfo.InvariantCulture;
    const string Title="小窗实测  ·  PR #39 R3  ·  v0.1.21";
    const string Ready="READY PR39-R3 msix";
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int l,t,r,b; }
    [StructLayout(LayoutKind.Sequential)] struct MonitorInfo {
        public int size; public Rect bounds,work; public uint flags;
    }
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string text);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window,out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window,out Rect rect);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr window,uint flags);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool GetMonitorInfo(IntPtr monitor,ref MonitorInfo info);
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr window);
    // Query by class; only inspect coordinates and state after verifying the PR process ID.
    static IntPtr Owned(int pid,string cls) {
        IntPtr w=IntPtr.Zero;
        for(int i=0;i<64;i++) {
            w=FindWindowEx(IntPtr.Zero,w,cls,null);
            if(w==IntPtr.Zero) break;
            uint owner; GetWindowThreadProcessId(w,out owner);
            if(owner==(uint)pid) return w;
        }
        return IntPtr.Zero;
    }
    static string Measure(int pid) {
        IntPtr main=Owned(pid,"PotatoRadar");
        string state=main==IntPtr.Zero?"unknown":IsIconic(main)?"minimized":IsWindowVisible(main)?"visible":"hidden";
        IntPtr mini=Owned(pid,"PotatoRadarMiniChromeless");
        Rect r;
        if(mini==IntPtr.Zero || !IsWindowVisible(mini) || !GetWindowRect(mini,out r)) return state+",0,,,,,,,,,";
        uint dpi=0;
        try { dpi=GetDpiForWindow(mini); } catch(EntryPointNotFoundException) {}
        var mon=new MonitorInfo { size=Marshal.SizeOf(typeof(MonitorInfo)) };
        string screen=GetMonitorInfo(MonitorFromWindow(mini,2),ref mon)
            ? String.Format(Inv,"{0},{1},{2},{3}",mon.bounds.l,mon.bounds.t,mon.bounds.r,mon.bounds.b) : ",,,";
        return String.Format(Inv,"{0},1,{1},{2},{3},{4},{5},{6}",state,r.l,r.t,r.r-r.l,r.b-r.t,dpi,screen);
    }
    static string Pick(string title,string filter) {
        using(var d=new OpenFileDialog()) {
            d.Title=title; d.Filter=filter; d.CheckFileExists=true;
            d.RestoreDirectory=true; d.Multiselect=false;
            return d.ShowDialog()==DialogResult.OK ? Path.GetFullPath(d.FileName) : null;
        }
    }
    // SHA-256 of the portable radar-app.exe assets from Simohara/potato-radar releases.
    const string Hash20="05faec030fed313ac7739f661528693522ec59642c3f2d98745cf723155ea0c1";
    const string Hash21="427424ef681f6bd3c31b946ffb1e9b87546d0f0c7b5610109e1ab42261e3a39b";
    internal static string OfficialVersion(string digest) {
        if(String.Equals(digest,Hash21,StringComparison.OrdinalIgnoreCase))return "0.1.21";
        if(String.Equals(digest,Hash20,StringComparison.OrdinalIgnoreCase))return "0.1.20";
        throw new Exception("所选文件与作者发布的 v0.1.21 或 v0.1.20 便携版单文件不匹配。请从作者的 Releases 页面下载对应版本的 radar-app.exe。不要选游戏、测试窗口或商店版。");
    }
    internal static string CheckOfficial(string path) {
        if(!path.EndsWith(".exe",StringComparison.OrdinalIgnoreCase) || String.Equals(path, Ui, StringComparison.OrdinalIgnoreCase))
            throw new Exception("请选作者原版 radar-app.exe，测试程序不能充当实战后台。");
        using(var file=File.OpenRead(path))
        using(var sha=SHA256.Create())
            return OfficialVersion(BitConverter.ToString(sha.ComputeHash(file)).Replace("-",""));
    }
    // The test UI is a local build, so verify its version and edition markers separately.
    internal static void CheckUI(string path) {
        bool version=false,store=false;
        const int overlap=96;
        byte[] buf=new byte[131072+overlap];
        using(var f=File.OpenRead(path)) {
            int n,keep=0;
            while((n=f.Read(buf,keep,buf.Length-keep))!=0) {
                int length=keep+n;
                string text=Encoding.ASCII.GetString(buf,0,length);
                if(text.Contains("potato-radar-version=0.1.21;") || text.Contains("potato-radar-version=v0.1.21;")) version=true;
                if(text.Contains("potato-radar-edition=msix;")) store=true;
                keep=Math.Min(overlap,length);
                Buffer.BlockCopy(buf,length-keep,buf,0,keep);
            }
        }
        if(!version || !store) throw new Exception("需要本包的 v0.1.21 测试窗口。请重新解压 R3 或在源码包运行 01_Build.cmd。");
    }
    static void CheckFolder(string path) {
        if(!Directory.Exists(path) || (File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)
            throw new Exception("请将整包解压到本机独立文件夹，勿使用链接目录或直接在云盘里运行。");
    }
    // Seed only this kit's private directory, never another installation. Preserve all later UI changes.
    internal static void PrepareData() {
        CheckFolder(RunDir); CheckFolder(Data);
        string file=Path.Combine(Data,"ui.json");
        if(!File.Exists(file)) {
            if(Directory.GetFileSystemEntries(Data).Length>0)
                throw new Exception("测试 data 已有其他文件且缺少配置。请重新解压到空目录。");
            const string initial=@"{""prefs"":{""share_asked"":true,""relay"":false,""stats"":false,""uploads"":[false,false,false,false],""update"":false,""personal"":false,""streamer"":false},""mini"":true,""locked"":false,""personal_on"":true,""seen"":""0.1.21"",""wide"":true,""ape_default_v1"":true,""sink_band_v1"":true,""score_v1"":true,""figs_clicked"":true}";
            using(var f=new FileStream(file,FileMode.CreateNew,FileAccess.Write,FileShare.None))
            using(var w=new StreamWriter(f,new UTF8Encoding(false))) w.Write(initial);
        }
        if((File.GetAttributes(file)&FileAttributes.ReparsePoint)!=0) throw new Exception("测试配置不接受链接文件。");
        // This is a guard for reusing settings saved by the app, not a general JSON deserializer.
        string cfg=Regex.Replace(File.ReadAllText(file),@"\s+","");
        if(!cfg.Contains("\"share_asked\":true") || !cfg.Contains("\"relay\":false") || !cfg.Contains("\"stats\":false") ||
           !cfg.Contains("\"uploads\":[false,false,false,false]") || cfg.Contains("\"stats\":true") || cfg.Contains("\"relay\":true"))
            throw new Exception("当前 data 不是关闭共享和统计的测试配置。请另解压一份，原目录会保留。");
    }
    static string Q(string value) {
        // A root path ends in a backslash, which must survive Windows argument quoting.
        return "\""+value+(value.EndsWith("\\",StringComparison.Ordinal)?"\\":"")+"\"";
    }
    static ProcessStartInfo Program(string path,string args) {
        var si=new ProcessStartInfo(path,args);
        si.WorkingDirectory=RunDir; si.UseShellExecute=false; si.CreateNoWindow=true;
        si.EnvironmentVariables.Remove("RADAR_PORT");
        si.EnvironmentVariables.Remove("RADAR_REPORT_PORT");
        si.EnvironmentVariables.Remove("RADAR_UPDATE_URL");
        return si;
    }
    static void Record(StreamWriter log,Stopwatch elapsed,string backend,string ev,bool alive,string geometry) {
        log.WriteLine(DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss.fff",Inv)+","+elapsed.ElapsedMilliseconds.ToString(Inv)+
            ",PR39-R3,0.1.21,"+backend+","+ev+","+(alive?"1":"0")+","+geometry);
    }
    internal static int Session(string backend,string game,string version) {
        bool official=version!=null;
        Console.Title=official?"Radar PR39 R3 | LIVE | v"+version:"Radar PR39 R3 | PREVIEW";
        PrepareData();
        Directory.CreateDirectory(Reports); CheckFolder(Reports);
        var si=Program(backend,"serve --port 0 --data "+Q(Data)+" --game "+Q(game)+" --model full");
        si.RedirectStandardInput=true; si.RedirectStandardOutput=true;
        si.EnvironmentVariables["RADAR_REPORT_PORT"]="1";
        Console.WriteLine("正在启动独立后台。请保留此窗口，结束时先退出雷达主窗口。");
        using(var server=Process.Start(si)) {
            try {
                var first=server.StandardOutput.ReadLineAsync();
                ushort port;
                if(!first.Wait(60000) || !ushort.TryParse(first.Result,NumberStyles.None,Inv,out port) || port==0 || server.HasExited)
                    throw new Exception("未收到有效的本机端口，请核对版本、游戏目录和重复启动情况。");
                // serve reports only its listening port on stdout.
                string csv=Path.Combine(Reports,"mini-"+DateTime.Now.ToString("yyyyMMdd-HHmmss-fff",Inv)+".csv");
                string label=official?"official-v"+version:"preview-v0.1.21";
                using(var f=new FileStream(csv,FileMode.CreateNew,FileAccess.Write,FileShare.Read))
                using(var log=new StreamWriter(f,new UTF8Encoding(false)))
                using(var app=Process.Start(Program(Ui,port.ToString(Inv)))) {
                    log.AutoFlush=true;
                    log.WriteLine("local_time,elapsed_ms,ui_build,base_version,backend,event,server_alive,main_state,visible,left,top,width,height,window_dpi,monitor_left,monitor_top,monitor_right,monitor_bottom");
                    Console.WriteLine("小窗贴底后最小化主窗。请勿在测试期间开启共享、统计或更新。");
                    Console.WriteLine(official?"实战中  ·  作者后台 v"+version+" 已连接，R3 小窗已启动。":"仅供预览  ·  公开版后台，预测与实况可能缺失。");
                    Console.WriteLine("位置记录  "+Path.GetFileName(csv));
                    var elapsed=Stopwatch.StartNew();
                    string prev=null;
                    bool lost=false;
                    while(!app.WaitForExit(200)) {
                        bool quit=!lost && server.HasExited;
                        if(quit) { lost=true; Console.WriteLine("后台已退出，请关闭雷达后重试。"); }
                        string s=Measure(app.Id);
                        if(prev!=s || quit) {
                            Record(log,elapsed,label,quit?"server_exit":"sample",!lost,s);
                            prev=s;
                        }
                    }
                    lost=lost || server.HasExited;
                    Record(log,elapsed,label,app.ExitCode==0?"ui_exit":"ui_error",!lost,"closed,0,,,,,,,,,");
                    if(app.ExitCode!=0 || lost) throw new Exception("本轮窗口或后台异常退出，实测尚未完成。");
                    Console.WriteLine("位置记录已保存。请对照收起前后的 left、top 以及显示器边界。文字、赛果和点击仍需人工确认。");
                }
            } finally {
                try { server.StandardInput.Close(); } catch(IOException) {}
                if(!server.WaitForExit(6000)) Console.WriteLine("后台暂未响应退出，请检查后台状态。");
            }
        }
        return 0;
    }
    [STAThread] static int Main(string[] args) {
        try {
            Console.OutputEncoding=new UTF8Encoding(false);
            if(args.Length==1 && args[0]=="--check") {
                CheckUI(Ui);
                if(OfficialVersion(Hash20)!="0.1.20" || OfficialVersion(Hash21)!="0.1.21") return 2;
                try { OfficialVersion(new string('0',64)); return 3; } catch(Exception) {}
                Console.WriteLine("R3 UI v0.1.21 msix verified. Backend allowlist checked.");
                return 0;
            }
            if(args.Length>1 || (args.Length==1 && args[0]!="--preview" && args[0]!="--live"))
                throw new Exception("请从 02_Play.cmd 或 03_Preview.cmd 进入。");
            bool official=args.Length==0 || args[0]=="--live";
            try { SetProcessDpiAwarenessContext(new IntPtr(-4)); } catch(EntryPointNotFoundException) {}
            Application.EnableVisualStyles();
            if(!File.Exists(Ui) || !File.Exists(Path.Combine(RunDir,"status.txt")) || File.ReadAllText(Path.Combine(RunDir,"status.txt")).Trim()!=Ready)
                throw new Exception("请完整解压 R3 成品。源码包需先双击 01_Build.cmd。");
            CheckUI(Ui);
            string backend=official?Pick("实战  ·  选择作者 v0.1.21 或 v0.1.20 便携版雷达","原版雷达 (radar-app.exe)|radar-app.exe|应用程序 (*.exe)|*.exe"):Ui;
            if(backend==null) return 0;
            string version=official?CheckOfficial(backend):null;
            string exe=Pick("选择游戏根目录的 WorldOfWarships.exe（仅定位，不会启动游戏）","WorldOfWarships.exe|WorldOfWarships.exe");
            if(exe==null) return 0;
            if(!Path.GetFileName(exe).Equals("WorldOfWarships.exe",StringComparison.OrdinalIgnoreCase))
                throw new Exception("请选择游戏根目录的 WorldOfWarships.exe。");
            string game=Path.GetDirectoryName(exe);
            string mode=official?"实战  ·  作者后台 v"+version+"  ·  SHA-256 已核对":"预览  ·  公开版后台，仅用于查看界面设置，可能没有实况";
            string message=mode+"\n"+backend+"\n\n游戏目录\n"+game+
                "\n\n请退出其他雷达。雷达会联网查询船表和战绩，独立保存对局到 run\\data。默认关闭共享、上传、统计和更新检查。位置日志只记录时间、版本、进程状态、窗口和显示器信息。是否开始？";
            if(MessageBox.Show(message,Title,MessageBoxButtons.OKCancel,MessageBoxIcon.Information,MessageBoxDefaultButton.Button2)!=DialogResult.OK) return 0;
            Directory.CreateDirectory(Data);
            if(official && CheckOfficial(backend)!=version) throw new Exception("所选程序已改变，请重新选择。");
            return Session(backend,game,version);
        } catch(Exception e) { Console.Error.WriteLine("STOP  "+e.Message); return 1; }
    }
}
